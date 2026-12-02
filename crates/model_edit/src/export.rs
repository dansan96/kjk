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

use asset_odyssey::anim::AnimationIr;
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
///   its hooks (`meshes`, `hooks`). A body also has its own clips, the
///   ones its file brings (`body_clips`). The same again for each name of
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
    files_with_inherited(project, settings, &|_, _| Ok(Vec::new())).map(|(files, _)| files)
}

/// The clips a body plays from its supermodel, in each game that has the
/// supermodel: for each, the supermodel's clips and those of the
/// supermodels under it (`kjk_game::viewer::chain_clips`). Or why none
/// could be read.
pub type Inherited = Result<Vec<Vec<std::sync::Arc<AnimationIr>>>, String>;

/// An export's files, each its name and bytes.
pub type Files = Vec<(String, Vec<u8>)>;

/// `files`, for a body whose supermodel chains `inherited` reads, given the
/// supermodel's name and the game the body is for, where it is known: the
/// project's (`ModelProject::game`), else the one its file names
/// (`Imported::game`). A clip of the body's own that moves it as the
/// inherited clip of its name does is left out (`body_clips`). Also which
/// clips were written and which were left out.
pub fn files_with_inherited(
    project: &crate::project::ModelProject,
    settings: &crate::project::ExportSettings,
    inherited: &dyn Fn(&str, Option<&str>) -> Inherited,
) -> Result<(Files, ClipsWritten), String> {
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
    // A body's own clips, such as one made in Blender. The game plays one
    // of them before its supermodel's clip of the same name.
    let (clips, said) = match body && !imported.model.animations.is_empty() {
        true => {
            let (chains, unread) = match supermodel.as_str() {
                "null" => (Vec::new(), None),
                named => {
                    match inherited(named, project.game.as_deref().or(imported.game.as_deref())) {
                        Ok(chains) => (chains, None),
                        Err(why) => (Vec::new(), Some(why)),
                    }
                }
            };
            let (clips, mut said) = body_clips(&imported.model, &project.adjust, &chains)?;
            said.unread = unread;
            (clips, said)
        }
        false => (Vec::new(), ClipsWritten::default()),
    };
    let written = |name: &str| match &body_nodes {
        Some(nodes) => {
            let mut nodes = nodes.clone();
            nodes[0].name = name.to_string();
            fmt_odyssey::mdl::written_tree_with_clips(
                name,
                &supermodel,
                &nodes,
                Some(animation_root(
                    &imported.model,
                    imported.animation_root.as_deref(),
                )),
                // The game multiplies every clip's place keys by the
                // model's animation scale: the source body's (1.06 on K1's
                // Sith trooper), times the project's scale, as the bones'
                // rest places are scaled.
                (
                    imported.model.animation_scale * project.adjust.scale,
                    &clips,
                ),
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
    Ok((out, said))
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

/// The clips of `model` (a body's own, read from its file) as
/// `fmt_odyssey::mdl::written_tree_with_clips` writes them, keyed on the
/// nodes `body_nodes` lists (a node keeps its number in the model). The
/// keys of a node under the model's own node are turned by the
/// adjustment's turn, as its rest place and turn are. The place keys are
/// not scaled here: the exported model's animation scale holds the
/// adjustment's scale (`files`), and the game multiplies them by it. A key of the model's own node is left out, as kjk
/// moves no model's own node by a clip.
///
/// `inherited` are the clips the body plays from its supermodels, one list
/// for each game that has the supermodel (`Inherited`). A clip of the body
/// that moves it as the inherited clip of its name does (`same_motion`), in
/// every one of those games, is left out, so the body plays the
/// supermodel's. A body from FBX does not say which game it is for, and a
/// clip the same as K1's but not as TSL's must still be written. A
/// clip brought back unchanged from Blender is one, and so is every clip
/// of a KOTOR body exported to FBX with its clips and read back. A clip
/// that is written and has no events or blend-in time of its own takes
/// the inherited clip's: FBX keeps neither, so a changed attack keeps its
/// `hit`. The events' times are stretched to the clip's length.
///
/// Refused when a clip's name does not fit a KOTOR clip's: 1 to 31
/// characters of plain text.
pub fn body_clips(
    model: &ModelIr,
    adjust: &Adjustment,
    inherited: &[Vec<std::sync::Arc<AnimationIr>>],
) -> Result<(Vec<fmt_odyssey::mdl::WrittenClip>, ClipsWritten), String> {
    use fmt_odyssey::mdl::{WrittenClip, WrittenTrack};
    let mut clips = Vec::with_capacity(model.animations.len());
    let mut said = ClipsWritten::default();
    for clip in &model.animations {
        let others: Vec<Option<&std::sync::Arc<AnimationIr>>> = (inherited.iter())
            .map(|chain| (chain.iter()).find(|other| other.name.eq_ignore_ascii_case(&clip.name)))
            .collect();
        let other = others.iter().flatten().next().copied();
        let same = !others.is_empty()
            && (others.iter())
                .all(|other| other.is_some_and(|other| same_motion(model, clip, other)));
        if same {
            said.same.push(clip.name.clone());
            continue;
        }
        if clip.name.is_empty() || clip.name.len() > 31 || !clip.name.is_ascii() {
            return Err(format!(
                "The clip {:?} cannot be exported. A clip's name has 1 to 31 letters, digits or signs, without accents.",
                clip.name
            ));
        }
        let tracks = (clip.tracks.iter())
            .filter_map(|track| {
                let node = model.node_index(&track.node).filter(|&node| node > 0)?;
                let parent = model.nodes[node].parent.filter(|&parent| parent < node);
                let top = parent.unwrap_or(0) == 0;
                let place = |key: [f32; 3]| if top { adjust.turned(key) } else { key };
                let turn = |key: [f32; 4]| {
                    if top {
                        quaternion_product(adjust.turn, key)
                    } else {
                        key
                    }
                };
                Some(WrittenTrack {
                    node,
                    positions: (track.positions.iter())
                        .map(|(at, key)| (*at, place(*key)))
                        .collect(),
                    orientations: (track.orientations.iter())
                        .map(|(at, key)| (*at, turn(*key)))
                        .collect(),
                })
            })
            .collect();
        // What FBX does not keep, from the inherited clip of the name.
        let stretch = other
            .filter(|other| other.length > 0.0)
            .map_or(1.0, |other| clip.length / other.length);
        let events = match other {
            Some(other) if clip.events.is_empty() => (other.events.iter())
                .map(|(at, event)| (at * stretch, event.clone()))
                .collect(),
            _ => clip.events.clone(),
        };
        let transition = match other {
            Some(other) if clip.events.is_empty() => other.transition,
            _ => clip.transition,
        };
        said.written.push(clip.name.clone());
        clips.push(WrittenClip {
            name: clip.name.clone(),
            length: clip.length,
            transition,
            events,
            tracks,
        });
    }
    Ok((clips, said))
}

/// Which of a body's own clips an export wrote (`body_clips`), by name, and
/// which it left out because they move the body as its supermodel's clips
/// of the same names do.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClipsWritten {
    pub written: Vec<String>,
    pub same: Vec<String>,
    /// Why the supermodel's clips could not be read, where they could not.
    /// Every clip of the body's own is written then.
    pub unread: Option<String>,
}

/// How far apart two clips pose `model` (`AnimationIr::local`), at every
/// key time of either clip: the largest gap
/// between a node's places, in meters, and between its turns, in degrees,
/// over the bones the clips can move: the model's animated nodes that a
/// skin binds (all its animated nodes, for a model with no skin). A hook
/// or a dummy is left out, as a clip read from FBX keys no node but a bone
/// (`read_clips`): the game's death clips move a body's `lightsaberhook`,
/// which no clip brought back from Blender does. Each clip's place keys
/// are scaled by the model's animation scale, as the game plays them.
pub fn motion_gap(model: &ModelIr, a: &AnimationIr, b: &AnimationIr) -> (f32, f32) {
    let length = a.length.min(b.length).max(0.0);
    let mut times: Vec<f32> = (a.tracks.iter().chain(&b.tracks))
        .flat_map(|track| {
            (track.positions.iter().map(|(at, _)| *at))
                .chain(track.orientations.iter().map(|(at, _)| *at))
        })
        .chain([0.0, length])
        .filter(|at| at.is_finite())
        .map(|at| at.clamp(0.0, length))
        .collect();
    times.sort_by(f32::total_cmp);
    times.dedup_by(|later, earlier| (*later - *earlier).abs() < 1e-5);
    // Not halfway between keys: a clip from Blender is keyed on every frame,
    // so a change shows at a key. Between keys, a clip keyed more often
    // blends a fast turn along the same path at another pace, as much as 7
    // degrees apart for a thumb that turns half a turn in two frames.
    let (bound_a, bound_b) = (a.bind(model), b.bind(model));
    let scale = model.animation_scale;
    let skinned: std::collections::HashSet<usize> = (model.meshes.iter())
        .filter_map(|mesh| mesh.skin.as_ref())
        .flat_map(|skin| skin.joints.iter().copied())
        .collect();
    let (mut place_gap, mut turn_gap) = (0.0f32, 0.0f32);
    for (n, node) in model.nodes.iter().enumerate().skip(1) {
        let bone = skinned.is_empty() || skinned.contains(&n);
        if !node.animated || !bone || (bound_a[n].is_none() && bound_b[n].is_none()) {
            continue;
        }
        let rest = (node.translation, node.rotation);
        for &at in &times {
            let (place_a, turn_a) = a.local(bound_a[n], rest, scale, at);
            let (place_b, turn_b) = b.local(bound_b[n], rest, scale, at);
            let apart = (0..3)
                .map(|i| (place_a[i] - place_b[i]).powi(2))
                .sum::<f32>();
            place_gap = place_gap.max(apart.sqrt());
            let length = |q: [f32; 4]| q.iter().map(|part| part * part).sum::<f32>().sqrt();
            let dot = (0..4).map(|i| turn_a[i] * turn_b[i]).sum::<f32>()
                / (length(turn_a) * length(turn_b)).max(f32::EPSILON);
            let degrees = 2.0 * dot.abs().min(1.0).acos().to_degrees();
            turn_gap = turn_gap.max(degrees);
        }
    }
    (place_gap, turn_gap)
}

/// The most two clips' places may differ, in meters, and their turns, in
/// degrees, for `same_motion`. Each of K1's Sith trooper's 267 clips,
/// exported by kjk, opened in Blender and exported again unchanged, stays
/// within 3.5 mm and 0.72 degrees of the game's clip. Blender keeps its
/// places in centimeters, with 32-bit numbers.
const SAME_PLACE: f32 = 0.005;
const SAME_TURN: f32 = 1.0;

/// The most two clips' lengths may differ for `same_motion`, in seconds:
/// half a frame at 24 frames a second.
const SAME_LENGTH: f32 = 1.0 / 48.0;

/// Whether clip `a` moves `model` as clip `b` does: their lengths within
/// `SAME_LENGTH`, and every node within `SAME_PLACE` and `SAME_TURN` of
/// the other clip's pose (`motion_gap`).
pub fn same_motion(model: &ModelIr, a: &AnimationIr, b: &AnimationIr) -> bool {
    if (a.length - b.length).abs() > SAME_LENGTH {
        return false;
    }
    let (place, turn) = motion_gap(model, a, b);
    place <= SAME_PLACE && turn <= SAME_TURN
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

#[cfg(test)]
mod tests {
    use super::*;
    use asset_odyssey::anim::{AnimationIr, NodeTrack};
    use asset_odyssey::model::{IDENTITY, NodeIr};

    /// A project turned a quarter about Z and scaled 2 times: the keys of
    /// a bone under the model's own node are turned, as its rest place and
    /// turn are. The keys of the bone under it are kept as they are. No key
    /// is scaled, as the model's animation scale holds the project's scale.
    /// A key of the model's own node is left out.
    #[test]
    fn body_clips_follow_the_adjustment() {
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let node = |name: &str, parent: Option<usize>| NodeIr {
            name: name.to_string(),
            parent,
            translation: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            world: IDENTITY,
            animated: true,
        };
        let track = |name: &str| NodeTrack {
            node: name.to_string(),
            positions: vec![(0.5, [1.0, 0.0, 0.0])],
            orientations: vec![(0.5, [0.0, 0.0, 0.0, 1.0])],
        };
        let model = ModelIr {
            name: "body".to_string(),
            supermodel: None,
            nodes: vec![
                node("body", None),
                node("hip", Some(0)),
                node("knee", Some(1)),
            ],
            meshes: Vec::new(),
            lights: Vec::new(),
            emitters: Vec::new(),
            animations: vec![AnimationIr {
                name: "kick".to_string(),
                length: 1.0,
                transition: 0.25,
                root: None,
                tracks: vec![track("body"), track("hip"), track("knee")],
                settings: Vec::new(),
                events: vec![(0.5, "hit".to_string())],
            }],
            animation_scale: 1.0,
            affected_by_fog: true,
            refusals: Vec::new(),
            folded: Vec::new(),
        };
        let adjust = Adjustment {
            origin: [0.0; 3],
            turn: [0.0, 0.0, half, half],
            scale: 2.0,
        };
        let (clips, _) = body_clips(&model, &adjust, &[]).unwrap();
        let clip = &clips[0];
        assert_eq!(
            (clip.name.as_str(), clip.length, clip.transition),
            ("kick", 1.0, 0.25)
        );
        assert_eq!(clip.events, vec![(0.5, "hit".to_string())]);
        let nodes: Vec<usize> = clip.tracks.iter().map(|track| track.node).collect();
        assert_eq!(nodes, [1, 2]);
        let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-5);
        let hip = &clip.tracks[0];
        assert!(
            near(hip.positions[0].1, [0.0, 1.0, 0.0]),
            "{:?}",
            hip.positions
        );
        let turn = hip.orientations[0].1;
        assert!(
            (turn[2] - half).abs() < 1e-5 && (turn[3] - half).abs() < 1e-5,
            "{turn:?}"
        );
        let knee = &clip.tracks[1];
        assert!(
            near(knee.positions[0].1, [1.0, 0.0, 0.0]),
            "{:?}",
            knee.positions
        );
        assert_eq!(knee.orientations[0].1, [0.0, 0.0, 0.0, 1.0]);
    }

    /// A body with one bone, and clips that lift the bone's place by
    /// `lift` meters and turn it by `degrees` about Z at 0.5 s.
    fn one_bone(clips: Vec<AnimationIr>) -> ModelIr {
        let node = |name: &str, parent: Option<usize>| NodeIr {
            name: name.to_string(),
            parent,
            translation: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            world: IDENTITY,
            animated: parent.is_some(),
        };
        ModelIr {
            name: "body".to_string(),
            supermodel: None,
            nodes: vec![node("body", None), node("hip", Some(0))],
            meshes: Vec::new(),
            lights: Vec::new(),
            emitters: Vec::new(),
            animations: clips,
            animation_scale: 1.0,
            affected_by_fog: true,
            refusals: Vec::new(),
            folded: Vec::new(),
        }
    }

    fn lifting(name: &str, lift: f32, degrees: f32) -> AnimationIr {
        let half = degrees.to_radians() / 2.0;
        AnimationIr {
            name: name.to_string(),
            length: 1.0,
            transition: 0.25,
            root: None,
            tracks: vec![NodeTrack {
                node: "hip".to_string(),
                positions: vec![(0.0, [0.0; 3]), (0.5, [0.0, 0.0, lift]), (1.0, [0.0; 3])],
                orientations: vec![
                    (0.0, [0.0, 0.0, 0.0, 1.0]),
                    (0.5, [0.0, 0.0, half.sin(), half.cos()]),
                    (1.0, [0.0, 0.0, 0.0, 1.0]),
                ],
            }],
            settings: Vec::new(),
            events: Vec::new(),
        }
    }

    /// Two clips half a millimeter and a quarter of a degree apart are the
    /// same motion. One 5 degrees apart, or 1 cm, or a frame longer, is not.
    #[test]
    fn same_motion_allows_blenders_rounding() {
        let model = one_bone(Vec::new());
        let game = lifting("walk", 0.1, 30.0);
        assert!(same_motion(&model, &lifting("walk", 0.1005, 30.25), &game));
        let (place, turn) = motion_gap(&model, &lifting("walk", 0.1005, 30.25), &game);
        assert!(
            (place - 0.0005).abs() < 1e-4 && (turn - 0.25).abs() < 0.01,
            "{place} {turn}"
        );
        assert!(!same_motion(&model, &lifting("walk", 0.1, 35.0), &game));
        assert!(!same_motion(&model, &lifting("walk", 0.11, 30.0), &game));
        let longer = AnimationIr {
            length: 1.0 + 1.0 / 24.0,
            ..lifting("walk", 0.1, 30.0)
        };
        assert!(!same_motion(&model, &longer, &game));
    }

    /// The export leaves out a clip that moves the body as its supermodel's
    /// does, and writes one that does not. The written clip takes the
    /// supermodel's events and blend-in time, which FBX does not keep, its
    /// events stretched to its length. Where a second game's supermodel has
    /// a walk of its own that differs, the walk is written too, as the body
    /// may be for that game.
    #[test]
    fn body_clips_leave_out_the_supermodels() {
        let changed = AnimationIr {
            length: 2.0,
            ..lifting("attack", 0.1, 60.0)
        };
        let model = one_bone(vec![lifting("walk", 0.1, 30.0), changed]);
        let inherited = vec![
            std::sync::Arc::new(lifting("walk", 0.1, 30.0)),
            std::sync::Arc::new(AnimationIr {
                transition: 0.1,
                events: vec![(0.5, "hit".to_string())],
                ..lifting("attack", 0.1, 30.0)
            }),
        ];
        let (clips, said) = body_clips(
            &model,
            &Adjustment::default(),
            std::slice::from_ref(&inherited),
        )
        .unwrap();
        assert_eq!(said.written, ["attack"]);
        assert_eq!(said.same, ["walk"]);
        assert_eq!(clips.len(), 1);
        assert_eq!(clips[0].transition, 0.1);
        assert_eq!(clips[0].events, vec![(1.0, "hit".to_string())]);
        let other_game = vec![std::sync::Arc::new(lifting("walk", 0.1, 45.0))];
        let (_, said) = body_clips(
            &model,
            &Adjustment::default(),
            &[inherited.clone(), other_game],
        )
        .unwrap();
        assert_eq!(said.written, ["walk", "attack"]);
        assert!(said.same.is_empty());
    }
}
