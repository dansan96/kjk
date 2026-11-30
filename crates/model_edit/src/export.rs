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
fn through(matrix: &asset_odyssey::model::Matrix, point: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|row| {
        matrix[row][0] * point[0]
            + matrix[row][1] * point[1]
            + matrix[row][2] * point[2]
            + matrix[row][3]
    })
}

/// A direction through a node's world matrix, without its place.
fn through_direction(matrix: &asset_odyssey::model::Matrix, vector: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|row| {
        matrix[row][0] * vector[0] + matrix[row][1] * vector[1] + matrix[row][2] * vector[2]
    })
}

fn unit(vector: [f32; 3]) -> [f32; 3] {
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
