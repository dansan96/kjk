//! Blender, for the model viewer's Open in Blender and for the round trip
//! check (`docs/LEVEL-EDIT.md`, "Working on a model in Blender").
//!
//! kjk ships no Blender script or add-on. It starts Blender with a short
//! Python expression on the command line (`--python-expr`): one that
//! imports a model, and for the check, one that exports it again as a
//! creator would, with custom properties ticked.

use std::path::{Path, PathBuf};

use crate::Imported;

/// The file in kjk's folder that keeps the path of Blender's program, once
/// it is set.
pub const PATH_FILE: &str = "blender-path.txt";

/// Blender's program: the one `KJK_BLENDER` names, else the one kept in
/// kjk's folder (`PATH_FILE`), else the newest Blender in the usual place
/// of the system: `Program Files\Blender Foundation\` on Windows,
/// `/Applications/Blender.app` on a Mac, and `blender` on the `PATH`
/// elsewhere.
pub fn find() -> Option<PathBuf> {
    let program = |path: PathBuf| path.is_file().then_some(path);
    if let Some(named) = std::env::var_os("KJK_BLENDER").map(PathBuf::from) {
        return program(named);
    }
    let kept = store::kjk_folder(|var| std::env::var(var).ok())
        .and_then(|kjk| std::fs::read_to_string(kjk.join(PATH_FILE)).ok())
        .map(|text| PathBuf::from(text.trim()));
    if let Some(found) = kept.and_then(program) {
        return Some(found);
    }
    if cfg!(windows) {
        let root = std::env::var_os("ProgramFiles")
            .map_or_else(|| PathBuf::from("C:\\Program Files"), PathBuf::from)
            .join("Blender Foundation");
        // The newest version first: "Blender 5.3" before "Blender 4.5".
        let mut versions: Vec<(Vec<u32>, PathBuf)> = std::fs::read_dir(&root)
            .ok()?
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                let numbers = (name.split(|c: char| !c.is_ascii_digit()))
                    .filter_map(|part| part.parse().ok())
                    .collect();
                program(entry.path().join("blender.exe")).map(|path| (numbers, path))
            })
            .collect();
        versions.sort();
        return versions.pop().map(|(_, path)| path);
    }
    if cfg!(target_os = "macos") {
        return program(PathBuf::from(
            "/Applications/Blender.app/Contents/MacOS/Blender",
        ));
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .find_map(|folder| program(folder.join("blender")))
}

/// A path as a Python raw string, refused when it holds a quote or a line
/// break, which a raw string cannot hold.
pub(crate) fn python_path(path: &Path) -> Result<String, String> {
    let shown = path.display().to_string();
    if shown.contains(['\'', '\n']) {
        return Err(format!(
            "{shown}: Blender cannot be given a path with a quote in it"
        ));
    }
    Ok(format!("r'{shown}'"))
}

/// The Python expression that clears Blender's scene and imports the FBX
/// file at `path`, with Blender's newer FBX importer where it has one, else
/// its older one.
pub fn import_script(path: &Path) -> Result<String, String> {
    let file = python_path(path)?;
    Ok(format!(
        "import bpy\n\
         for thing in list(bpy.data.objects):\n    bpy.data.objects.remove(thing)\n\
         try:\n    bpy.ops.wm.fbx_import(filepath={file})\n\
         except Exception:\n    bpy.ops.import_scene.fbx(filepath={file})\n"
    ))
}

/// The FBX file at `fbx` taken through Blender (`blender`, its program)
/// with no window: imported as Open in Blender imports it, then exported
/// to `back` by Blender's own FBX exporter, with custom properties ticked,
/// as kjk's help tells a creator to export.
pub fn through_blender(blender: &Path, fbx: &Path, back: &Path) -> Result<(), String> {
    let script = format!(
        "{}bpy.ops.export_scene.fbx(filepath={}, use_custom_props=True)\n",
        import_script(fbx)?,
        python_path(back)?
    );
    let ran = std::process::Command::new(blender)
        .args([
            "--background",
            "--factory-startup",
            "--python-exit-code",
            "1",
        ])
        .arg("--python-expr")
        .arg(&script)
        .output()
        .map_err(|error| format!("Failed to start {}: {error}", blender.display()))?;
    if !ran.status.success() || !back.is_file() {
        let said = String::from_utf8_lossy(&ran.stderr);
        let last: Vec<&str> = said.lines().rev().take(5).collect();
        return Err(format!(
            "Blender did not write {}: {}",
            back.display(),
            last.into_iter().rev().collect::<Vec<_>>().join(" | ")
        ));
    }
    Ok(())
}

/// How a model read back after the trip through Blender compares with the
/// model before it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Comparison {
    /// The triangles before and after.
    pub triangles: (usize, usize),
    /// The triangles of each that found no match in the other: the same
    /// three corners, in the same turning order, each with its place,
    /// normal and texture place within the tolerances.
    pub unmatched: (usize, usize),
    /// The largest difference between matched corners: in place (meters),
    /// in normal (length of the difference) and in texture place.
    pub most_place: f32,
    pub most_normal: f32,
    pub most_uv: f32,
    /// The hooks before and after, and the largest distance between hooks
    /// of the same name (meters). A hook missing from either is in
    /// `hooks_missing`.
    pub hooks: (usize, usize),
    pub most_hook: f32,
    pub hooks_missing: Vec<String>,
    /// The meshes whose KOTOR settings (self-illumination, transparency
    /// hint, shadow, alpha) differ, by number.
    pub settings_differ: Vec<usize>,
}

/// The place tolerance (meters), the normal's and the texture place's.
pub const PLACE_NEAR: f32 = 1e-4;
pub const NORMAL_NEAR: f32 = 1e-2;
pub const UV_NEAR: f32 = 1e-4;

impl Comparison {
    /// Whether the trip changed nothing beyond the tolerances.
    pub fn unchanged(&self) -> bool {
        self.triangles.0 == self.triangles.1
            && self.unmatched == (0, 0)
            && self.hooks.0 == self.hooks.1
            && self.hooks_missing.is_empty()
            && self.most_hook <= PLACE_NEAR
            && self.settings_differ.is_empty()
    }

    /// What the comparison found, in a sentence or two for the panel.
    pub fn said(&self) -> String {
        let verdict = if self.unchanged() {
            "The model came back from Blender unchanged."
        } else {
            "The model came back from Blender changed."
        };
        format!(
            "{verdict} Triangles {} before and {} after, {} and {} without a match. The largest \
             difference is {:.6} m in place, {:.6} in normal and {:.6} in texture place. Hooks \
             {} before and {} after, the largest move {:.6} m.",
            self.triangles.0,
            self.triangles.1,
            self.unmatched.0,
            self.unmatched.1,
            self.most_place,
            self.most_normal,
            self.most_uv,
            self.hooks.0,
            self.hooks.1,
            self.most_hook
        )
    }
}

/// A triangle's corners: place, normal and texture place.
type Corner = ([f32; 3], [f32; 3], [f32; 2]);

fn triangles(imported: &Imported) -> Vec<[Corner; 3]> {
    (imported.model.meshes.iter())
        .flat_map(|mesh| {
            mesh.indices.as_chunks::<3>().0.iter().map(move |&corners| {
                corners.map(|at| {
                    let at = at as usize;
                    (
                        mesh.positions.get(at).copied().unwrap_or([0.0; 3]),
                        mesh.normals.get(at).copied().unwrap_or([0.0; 3]),
                        mesh.uv1.get(at).copied().unwrap_or([0.0; 2]),
                    )
                })
            })
        })
        .collect()
}

fn distance<const N: usize>(a: [f32; N], b: [f32; N]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b) * (a - b))
        .sum::<f32>()
        .sqrt()
}

/// The middle of a triangle, as a cell of a grid `PLACE_NEAR * 10` wide, to
/// find the triangles near another quickly.
fn cell(triangle: &[Corner; 3]) -> [i64; 3] {
    let size = f64::from(PLACE_NEAR) * 10.0;
    [0, 1, 2].map(|axis| {
        let middle = triangle
            .iter()
            .map(|corner| f64::from(corner.0[axis]))
            .sum::<f64>()
            / 3.0;
        (middle / size).floor() as i64
    })
}

/// `before` and `after` compared: each triangle matched with one of the
/// other model's near it whose corners match in the same turning order, and
/// the hooks and the meshes' settings compared.
pub fn compare(before: &Imported, after: &Imported) -> Comparison {
    let (old, new) = (triangles(before), triangles(after));
    let mut grid: std::collections::HashMap<[i64; 3], Vec<usize>> =
        std::collections::HashMap::new();
    for (at, triangle) in old.iter().enumerate() {
        grid.entry(cell(triangle)).or_default().push(at);
    }
    let mut used = vec![false; old.len()];
    let mut comparison = Comparison {
        triangles: (old.len(), new.len()),
        ..Comparison::default()
    };
    let mut unmatched_new = 0;
    for triangle in &new {
        let [x, y, z] = cell(triangle);
        let mut found = None;
        'search: for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    for &at in grid.get(&[x + dx, y + dy, z + dz]).into_iter().flatten() {
                        if used[at] {
                            continue;
                        }
                        // The same corners, starting at any of the three,
                        // in the same turning order.
                        for turn in 0..3 {
                            let near = (0..3).all(|corner| {
                                let (a, b) = (old[at][(corner + turn) % 3], triangle[corner]);
                                distance(a.0, b.0) <= PLACE_NEAR
                                    && distance(a.1, b.1) <= NORMAL_NEAR
                                    && distance(a.2, b.2) <= UV_NEAR
                            });
                            if near {
                                found = Some((at, turn));
                                break 'search;
                            }
                        }
                    }
                }
            }
        }
        match found {
            Some((at, turn)) => {
                used[at] = true;
                for corner in 0..3 {
                    let (a, b) = (old[at][(corner + turn) % 3], triangle[corner]);
                    comparison.most_place = comparison.most_place.max(distance(a.0, b.0));
                    comparison.most_normal = comparison.most_normal.max(distance(a.1, b.1));
                    comparison.most_uv = comparison.most_uv.max(distance(a.2, b.2));
                }
            }
            None => unmatched_new += 1,
        }
    }
    comparison.unmatched = (used.iter().filter(|used| !**used).count(), unmatched_new);
    comparison.hooks = (before.hooks.len(), after.hooks.len());
    for (name, point) in &before.hooks {
        match after.hooks.iter().find(|(other, _)| other == name) {
            Some((_, other)) => {
                comparison.most_hook = comparison.most_hook.max(distance(*point, *other))
            }
            None => comparison.hooks_missing.push(name.clone()),
        }
    }
    for (name, _) in &after.hooks {
        if !before.hooks.iter().any(|(other, _)| other == name) {
            comparison.hooks_missing.push(name.clone());
        }
    }
    for (number, (a, b)) in before
        .model
        .meshes
        .iter()
        .zip(&after.model.meshes)
        .enumerate()
    {
        let same = a.self_illum == b.self_illum
            && a.transparency_hint == b.transparency_hint
            && a.shadow == b.shadow
            && (a.alpha - b.alpha).abs() < 1e-6;
        if !same {
            comparison.settings_differ.push(number);
        }
    }
    comparison
}
