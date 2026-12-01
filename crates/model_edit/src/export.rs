//! An imported model made into the pieces of a KOTOR model, which
//! `fmt_odyssey::mdl::written_with_hooks` lays out as an MDL and an MDX
//! that kjk reads (`docs/LEVEL-EDIT.md`, "Model projects").
//!
//! The model's adjustment (`project::Adjustment`) is applied to its
//! vertices and its hooks here, so the written model is the model as the
//! viewer shows it, with its origin where the game holds it. Texture places
//! are written as the KOTOR games keep them, counted up from the image's
//! bottom row, as the FBX file had them before the import flipped them for
//! kjk's drawing (`import`). A mesh with more vertices than a KOTOR mesh
//! can number (65,535) is cut into several meshes.

use asset_odyssey::model::ModelIr;
use fmt_odyssey::mdl::{WrittenHook, WrittenMesh};

use crate::project::Adjustment;

/// The most vertices a KOTOR mesh can number: its faces count them with
/// 16 bits.
pub const MOST_VERTICES: usize = u16::MAX as usize;

impl Adjustment {
    /// A point of the model as read, as the adjusted model has it: moved so
    /// that the origin is at 0, turned, then scaled.
    pub fn apply(&self, point: [f32; 3]) -> [f32; 3] {
        let moved = [0, 1, 2].map(|axis| point[axis] - self.origin[axis]);
        self.turned(moved).map(|value| value * self.scale)
    }

    /// A direction turned by the adjustment's turn (a normal: the scale is
    /// the same along every axis, so it does not change a direction).
    pub fn turned(&self, vector: [f32; 3]) -> [f32; 3] {
        let [x, y, z, w] = self.turn;
        let q = [x, y, z];
        let cross = |a: [f32; 3], b: [f32; 3]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        // v + 2w (q × v) + 2 q × (q × v), for a unit quaternion.
        let t = cross(q, vector).map(|value| value * 2.0);
        let u = cross(q, t);
        [0, 1, 2].map(|axis| vector[axis] + w * t[axis] + u[axis])
    }
}

/// A point through a node's world matrix, which the games keep as
/// `[row][column]` with the place in the last column.
pub(crate) fn through(matrix: &asset_odyssey::model::Matrix, point: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|row| {
        matrix[row][0] * point[0]
            + matrix[row][1] * point[1]
            + matrix[row][2] * point[2]
            + matrix[row][3]
    })
}

/// A direction through a node's world matrix, without its place.
pub(crate) fn through_direction(
    matrix: &asset_odyssey::model::Matrix,
    vector: [f32; 3],
) -> [f32; 3] {
    [0, 1, 2].map(|row| {
        matrix[row][0] * vector[0] + matrix[row][1] * vector[1] + matrix[row][2] * vector[2]
    })
}

pub(crate) fn unit(vector: [f32; 3]) -> [f32; 3] {
    let length = vector.iter().map(|value| value * value).sum::<f32>().sqrt();
    if length > 0.0 {
        vector.map(|value| value / length)
    } else {
        [0.0, 0.0, 1.0]
    }
}

/// `model`'s meshes as a KOTOR model's, adjusted by `adjust`. Each is named
/// `name` and its number (`name0`, `name1`, …), and drawn with the texture
/// `texture` names for the texture key it has (`None` for a mesh without
/// one). A texture's name is a resource's: at most 16 characters.
pub fn meshes(
    model: &ModelIr,
    adjust: &Adjustment,
    name: &str,
    texture: impl Fn(Option<&str>) -> String,
) -> Vec<WrittenMesh> {
    let mut written: Vec<WrittenMesh> = Vec::new();
    for mesh in &model.meshes {
        let world = model.nodes.get(mesh.node).map(|node| node.world);
        let place = |point: [f32; 3]| {
            let point = world.as_ref().map_or(point, |world| through(world, point));
            adjust.apply(point)
        };
        let normal = |vector: [f32; 3]| {
            let vector = (world.as_ref()).map_or(vector, |world| through_direction(world, vector));
            unit(adjust.turned(vector))
        };
        let texture = texture(mesh.texture.as_deref());
        let start = |written: &mut Vec<WrittenMesh>| {
            written.push(WrittenMesh {
                name: format!("{name}{}", written.len()),
                texture: texture.clone(),
                ..WrittenMesh::default()
            });
            written.len() - 1
        };
        let mut at = start(&mut written);
        // Each vertex of `mesh` that the piece being written has taken, by
        // its number in `mesh`.
        let mut taken: std::collections::HashMap<u32, u16> = std::collections::HashMap::new();
        for triangle in mesh.indices.as_chunks::<3>().0 {
            let new = triangle
                .iter()
                .filter(|corner| !taken.contains_key(corner))
                .count();
            if written[at].positions.len() + new > MOST_VERTICES {
                at = start(&mut written);
                taken.clear();
            }
            let mut corners = [0u16; 3];
            for (side, &corner) in triangle.iter().enumerate() {
                let piece = &mut written[at];
                corners[side] = *taken.entry(corner).or_insert_with(|| {
                    let source = corner as usize;
                    let position = mesh.positions.get(source).copied().unwrap_or([0.0; 3]);
                    let normal_read = mesh.normals.get(source).copied().unwrap_or([0.0, 0.0, 1.0]);
                    let uv = mesh.uv1.get(source).copied().unwrap_or([0.0, 0.0]);
                    piece.positions.push(place(position));
                    piece.normals.push(normal(normal_read));
                    // The import counted down from the top row; the games
                    // count up from the bottom row.
                    piece.uv1.push([uv[0], 1.0 - uv[1]]);
                    piece.uv2.push([0.0, 0.0]);
                    (piece.positions.len() - 1) as u16
                });
            }
            written[at].triangles.push(corners);
        }
    }
    written.retain(|piece| !piece.triangles.is_empty());
    for (number, piece) in written.iter_mut().enumerate() {
        piece.name = format!("{name}{number}");
    }
    written
}

/// The environment map the shine's TXI names: the cube map the games' own
/// guns shine with, in both games.
pub const SHINE_CUBE: &str = "cm_baremetal";

/// What is wrong with `name` as a resource's name, if anything is: 1 to 16
/// characters, each a lowercase letter, a digit or `_`.
pub fn resref_problem(name: &str) -> Option<String> {
    if name.is_empty() || name.len() > 16 {
        return Some("use 1 to 16 characters".to_string());
    }
    let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    (!name.chars().all(allowed))
        .then(|| "use lowercase letters, digits and underscores".to_string())
}

/// `image` made no larger than `size` along its longest side, if a size is
/// given and the image is larger.
fn fitted(image: image::DynamicImage, size: Option<u32>) -> image::DynamicImage {
    match size {
        Some(size) if image.width().max(image.height()) > size => {
            image.resize(size, size, image::imageops::FilterType::Triangle)
        }
        _ => image,
    }
}

pub(crate) fn png(image: &image::DynamicImage) -> Result<Vec<u8>, String> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut bytes, image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(bytes.into_inner())
}

/// Every file `project` exports as `settings` say, by its file name:
///
/// - `MODEL.mdl` and `MODEL.mdx`: the model as the viewer shows it, with
///   its hooks (`meshes`, `hooks`). The same again for each name of
///   `settings.also`, in its order, each file naming its own model.
/// - `TEXTURE.png`: each color texture, at most `settings.size` pixels
///   along its longest side. A model of several textures names them
///   `TEXTURE`, `TEXTURE_2`, … in the order its meshes use them.
/// - `TEXTURE_normal.png`, `TEXTURE_roughness.png` and
///   `TEXTURE_metallic.png`: the maps of the material that draws the
///   texture, as large as the color texture, for a renderer that draws
///   them. kjk draws none of them yet.
/// - With `settings.shine`: the metallic map made into the color texture's
///   alpha, one minus it, so a metal texel lets the environment map shine
///   through as the games draw it, and `TEXTURE.txi` naming `SHINE_CUBE`.
///   Refused for a texture without a metallic map.
pub fn files(
    project: &crate::project::ModelProject,
    settings: &crate::project::ExportSettings,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    if let Some(problem) = resref_problem(&settings.model) {
        return Err(format!(
            "Invalid model name {:?}: {problem}.",
            settings.model
        ));
    }
    if let Some(problem) = resref_problem(&settings.texture) {
        return Err(format!(
            "Invalid texture name {:?}: {problem}.",
            settings.texture
        ));
    }
    for name in &settings.also {
        if let Some(problem) = resref_problem(name) {
            return Err(format!("Invalid model name {name:?}: {problem}."));
        }
    }
    let source = project.source_path();
    let imported = crate::import(&source)?;
    // Each texture key the meshes use, in the order they use them, with
    // its name.
    let mut names: Vec<(String, String)> = Vec::new();
    // The plain stand-in of a mesh without a texture is no texture of the
    // model: such a mesh is written with none.
    let plain = format!("{}{}", crate::TEXTURE_PREFIX, crate::PLAIN_TEXTURE);
    for key in (imported.model.meshes.iter())
        .filter_map(|mesh| mesh.texture.clone())
        .filter(|key| *key != plain)
    {
        if !names.iter().any(|(known, _)| *known == key) {
            let name = match names.len() {
                0 => settings.texture.clone(),
                more => format!("{}_{}", settings.texture, more + 1),
            };
            if let Some(problem) = resref_problem(&name) {
                return Err(format!("Invalid texture name {name:?}: {problem}."));
            }
            names.push((key, name));
        }
    }
    let name_of = |key: Option<&str>| {
        (names.iter())
            .find(|(known, _)| Some(known.as_str()) == key)
            .map_or_else(String::new, |(_, name)| name.clone())
    };
    let body = is_body(&imported.model);
    let supermodel = match settings.supermodel.trim() {
        "" => imported
            .supermodel
            .clone()
            .unwrap_or_else(|| "null".to_string()),
        named => named.to_string(),
    };
    let meshes = meshes(&imported.model, &project.adjust, &settings.model, name_of);
    let hooks = hooks(&project.hooks, &project.adjust);
    let body_nodes = match body {
        true => Some(body_nodes(
            &imported.model,
            project,
            &settings.model,
            name_of,
        )?),
        false => None,
    };
    let written = |name: &str| match &body_nodes {
        Some(nodes) => {
            let mut nodes = nodes.clone();
            nodes[0].name = name.to_string();
            fmt_odyssey::mdl::written_tree(
                name,
                &supermodel,
                &nodes,
                Some(animation_root(
                    &imported.model,
                    imported.animation_root.as_deref(),
                )),
            )
        }
        None => fmt_odyssey::mdl::written_with_hooks(name, &meshes, &hooks),
    };
    let (mdl, mdx) = written(&settings.model).map_err(|error| error.to_string())?;
    let mut out = vec![
        (format!("{}.mdl", settings.model), mdl),
        (format!("{}.mdx", settings.model), mdx),
    ];
    let mut named = vec![settings.model.as_str()];
    for name in &settings.also {
        if named.contains(&name.as_str()) {
            continue;
        }
        named.push(name);
        let (mdl, mdx) = written(name).map_err(|error| error.to_string())?;
        out.push((format!("{name}.mdl"), mdl));
        out.push((format!("{name}.mdx"), mdx));
    }

    let maps = crate::map_images(&source)?;
    let decode = |bytes: &[u8]| image::load_from_memory(bytes).map_err(|error| error.to_string());
    for (key, name) in &names {
        let material = (imported.materials.iter())
            .find(|material| material.drawn.as_deref() == Some(key.as_str()))
            .map(|material| material.name.clone());
        let map = |kind: crate::MapKind| {
            (maps.iter()).find(|map| Some(&map.material) == material.as_ref() && map.kind == kind)
        };
        let color = &imported.textures[key];
        let rgba = image::RgbaImage::from_raw(color.width, color.height, color.mips[0].clone())
            .ok_or_else(|| format!("{name}: the color texture's size does not match"))?;
        let mut color = image::DynamicImage::ImageRgba8(rgba);
        color = fitted(color, settings.size);
        let (width, height) = (color.width(), color.height());
        if settings.shine {
            let metallic = map(crate::MapKind::Metallic).ok_or(format!(
                "{name}: the shine needs a metallic map, and the material has none"
            ))?;
            let metallic = decode(&metallic.bytes)?
                .resize_exact(width, height, image::imageops::FilterType::Triangle)
                .to_luma8();
            let mut shining = color.to_rgba8();
            for (texel, metal) in shining.pixels_mut().zip(metallic.pixels()) {
                texel.0[3] = 255 - metal.0[0];
            }
            color = image::DynamicImage::ImageRgba8(shining);
            out.push((
                format!("{name}.txi"),
                format!("envmaptexture {SHINE_CUBE}\n").into_bytes(),
            ));
        }
        out.push((format!("{name}.png"), png(&color)?));
        for (kind, suffix) in [
            (crate::MapKind::Normal, "normal"),
            (crate::MapKind::Roughness, "roughness"),
            (crate::MapKind::Metallic, "metallic"),
        ] {
            if let Some(found) = map(kind) {
                let image = decode(&found.bytes)?.resize_exact(
                    width,
                    height,
                    image::imageops::FilterType::Triangle,
                );
                out.push((format!("{name}_{suffix}.png"), png(&image)?));
            }
        }
    }
    Ok(out)
}

/// Writes `files` into `folder`, making it if it is not there. The paths of
/// the files written.
pub fn write(
    folder: &std::path::Path,
    files: &[(String, Vec<u8>)],
) -> Result<Vec<std::path::PathBuf>, String> {
    std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let mut written = Vec::new();
    for (name, bytes) in files {
        let path = folder.join(name);
        std::fs::write(&path, bytes).map_err(|error| format!("{}: {error}", path.display()))?;
        written.push(path);
    }
    Ok(written)
}

/// The node of `model` a body's clips animate from down: the highest
/// animated node (a bone, or a node over the bones), K1's `cutscenedummy`.
/// The model's own node where there is no one such node.
fn animation_root(model: &ModelIr, named: Option<&str>) -> usize {
    if let Some(found) = named
        .and_then(|name| (model.nodes.iter()).position(|node| node.name.eq_ignore_ascii_case(name)))
    {
        return found;
    }
    let tops: Vec<usize> = (model.nodes.iter().enumerate())
        .filter(|(_, node)| node.animated)
        .filter(|(_, node)| {
            node.parent
                .is_none_or(|parent| !model.nodes[parent].animated)
        })
        .map(|(index, _)| index)
        .collect();
    match tops.as_slice() {
        [top] => *top,
        _ => 0,
    }
}

/// Whether `model` is a body: it has bones, and a mesh bound to them.
pub fn is_body(model: &ModelIr) -> bool {
    model.nodes.len() > 1 && model.meshes.iter().any(|mesh| mesh.skin.is_some())
}

/// A turn as a quaternion (x y z w), from a matrix the games keep, rows
/// first, whose first three columns are one long.
fn quaternion_of(m: &asset_odyssey::model::Matrix) -> [f32; 4] {
    let trace = m[0][0] + m[1][1] + m[2][2];
    let q = if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        [
            (m[2][1] - m[1][2]) / s,
            (m[0][2] - m[2][0]) / s,
            (m[1][0] - m[0][1]) / s,
            s / 4.0,
        ]
    } else if m[0][0] > m[1][1] && m[0][0] > m[2][2] {
        let s = (1.0 + m[0][0] - m[1][1] - m[2][2]).sqrt() * 2.0;
        [
            s / 4.0,
            (m[0][1] + m[1][0]) / s,
            (m[0][2] + m[2][0]) / s,
            (m[2][1] - m[1][2]) / s,
        ]
    } else if m[1][1] > m[2][2] {
        let s = (1.0 + m[1][1] - m[0][0] - m[2][2]).sqrt() * 2.0;
        [
            (m[0][1] + m[1][0]) / s,
            s / 4.0,
            (m[1][2] + m[2][1]) / s,
            (m[0][2] - m[2][0]) / s,
        ]
    } else {
        let s = (1.0 + m[2][2] - m[0][0] - m[1][1]).sqrt() * 2.0;
        [
            (m[0][2] + m[2][0]) / s,
            (m[1][2] + m[2][1]) / s,
            s / 4.0,
            (m[1][0] - m[0][1]) / s,
        ]
    };
    let length = q
        .iter()
        .map(|part| part * part)
        .sum::<f32>()
        .sqrt()
        .max(f32::EPSILON);
    q.map(|part| part / length)
}

fn quaternion_product([ax, ay, az, aw]: [f32; 4], [bx, by, bz, bw]: [f32; 4]) -> [f32; 4] {
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// The node tree of a body (`is_body`) as `fmt_odyssey::mdl::written_tree`
/// writes it, adjusted as the project says. The first node is the model's
/// own, then each of the model's other nodes (its bones, hooks and other
/// empty nodes) at its rest place and turn in its parent's, the
/// adjustment's scale, turn and origin in their places. Then each mesh,
/// under the model's node, with its vertices adjusted, and a skin mesh with
/// its bones and weights. A mesh of more vertices than a KOTOR mesh can
/// number is cut as `meshes` cuts one. A project's hook that is no node of
/// the model hangs under the model's node.
pub fn body_nodes(
    model: &ModelIr,
    project: &crate::project::ModelProject,
    name: &str,
    texture: impl Fn(Option<&str>) -> String,
) -> Result<Vec<fmt_odyssey::mdl::WrittenNode>, String> {
    use fmt_odyssey::mdl::{WrittenNode, WrittenSkin};
    let adjust = &project.adjust;
    // Each node's place and turn in the model's space, adjusted.
    let worlds: Vec<([f32; 3], [f32; 4])> = (model.nodes.iter())
        .map(|node| {
            let world = node.world;
            let place = [world[0][3], world[1][3], world[2][3]];
            (
                adjust.apply(place),
                quaternion_product(adjust.turn, quaternion_of(&world)),
            )
        })
        .collect();
    let still = |name: &str, parent: Option<usize>| WrittenNode {
        name: name.to_string(),
        parent,
        orientation: [0.0, 0.0, 0.0, 1.0],
        ..WrittenNode::default()
    };
    let mut nodes = vec![still(name, None)];
    for (index, node) in model.nodes.iter().enumerate().skip(1) {
        let parent = node.parent.filter(|&parent| parent < index).unwrap_or(0);
        let (at, turn) = worlds[index];
        let (parent_at, parent_turn) = if parent == 0 {
            ([0.0; 3], [0.0, 0.0, 0.0, 1.0])
        } else {
            worlds[parent]
        };
        let back = [
            -parent_turn[0],
            -parent_turn[1],
            -parent_turn[2],
            parent_turn[3],
        ];
        let gap = [
            at[0] - parent_at[0],
            at[1] - parent_at[1],
            at[2] - parent_at[2],
        ];
        let mut placed = still(&node.name, Some(parent));
        placed.position = Adjustment {
            origin: [0.0; 3],
            turn: back,
            scale: 1.0,
        }
        .turned(gap);
        placed.orientation = quaternion_product(back, turn);
        nodes.push(placed);
    }
    for (name_at, mesh) in model.meshes.iter().enumerate() {
        let single = ModelIr {
            meshes: vec![mesh.clone()],
            ..model.clone()
        };
        let pieces = meshes(&single, adjust, &format!("{name}{name_at}_"), &texture);
        // Each piece keeps the vertices of `mesh` it took, in order: the
        // skin of each is read off by matching places, so a piece of a cut
        // mesh keeps its vertices' bones.
        for (number, piece) in pieces.into_iter().enumerate() {
            let skin = mesh.skin.as_ref().map(|skin| {
                let mut vertex_bones = Vec::with_capacity(piece.positions.len());
                let mut vertex_weights = Vec::with_capacity(piece.positions.len());
                let adjusted: Vec<[f32; 3]> = mesh
                    .positions
                    .iter()
                    .map(|point| adjust.apply(*point))
                    .collect();
                let mut lookup: std::collections::HashMap<[u32; 3], usize> =
                    std::collections::HashMap::new();
                for (at, point) in adjusted.iter().enumerate() {
                    lookup.entry(point.map(f32::to_bits)).or_insert(at);
                }
                for point in &piece.positions {
                    let source = lookup.get(&point.map(f32::to_bits)).copied().unwrap_or(0);
                    vertex_bones.push(skin.vertex_joints.get(source).copied().unwrap_or([0; 4]));
                    vertex_weights
                        .push(skin.vertex_weights.get(source).copied().unwrap_or([0.0; 4]));
                }
                WrittenSkin {
                    bones: skin.joints.clone(),
                    vertex_bones,
                    vertex_weights,
                }
            });
            let mut placed = still(&format!("{name}{}", nodes.len()), Some(0));
            placed.name = if number == 0 {
                format!("{name}{name_at}")
            } else {
                format!("{name}{name_at}_{number}")
            };
            let mut piece = piece;
            piece.name = placed.name.clone();
            placed.mesh = Some(piece);
            placed.skin = skin;
            nodes.push(placed);
        }
    }
    for (hook, point) in &project.hooks {
        if !nodes.iter().any(|node| node.name == *hook) {
            let mut placed = still(hook, Some(0));
            placed.position = adjust.apply(*point);
            nodes.push(placed);
        }
    }
    if nodes.iter().any(|node| node.name.len() >= 32) {
        return Err("a node's name is 32 characters or longer".into());
    }
    Ok(nodes)
}

/// `hooks`, each a name and a point of the model as read, as the adjusted
/// model has them.
pub fn hooks(hooks: &[(String, [f32; 3])], adjust: &Adjustment) -> Vec<WrittenHook> {
    (hooks.iter())
        .map(|(name, point)| WrittenHook {
            name: name.clone(),
            position: adjust.apply(*point),
        })
        .collect()
}
