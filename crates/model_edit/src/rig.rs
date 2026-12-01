//! A model project bound to a KOTOR body's skeleton: the auto-rig
//! (`docs/LEVEL-EDIT.md`, "Rigging a body").
//!
//! The project's meshes, as the viewer shows them, are bound to the bones
//! of a KOTOR body, such as K1's Sith trooper `n_sithsoldier`, so the game
//! poses the new body as it poses that one. The rig keeps the KOTOR
//! skeleton's joints where they are, so the game's animations fit it. It
//! goes in five steps:
//!
//! 1. The meshes are scaled to the KOTOR body's height, their feet on its
//!    ground and their middle over its middle.
//! 2. The skeleton is fitted to the new body's arms: each upper arm bone is
//!    turned about its shoulder so the arm points at the new body's hand.
//!    A new body's arms rarely hang as steeply as KOTOR's arm bones.
//! 3. The meshes are weighted to the fitted skeleton's bones, those the
//!    KOTOR body's own meshes have weight on. Blender's automatic weights
//!    are used where Blender is found (`Weigher::Blender`). Else kjk weighs
//!    each vertex by its distance to the bones (`Weigher::Own`), which is
//!    rougher.
//! 4. Metal is rigid: a vertex that is metal in its material's metallic
//!    map, and that mostly follows a forearm or a hand, follows that
//!    forearm alone. So a forearm plate moves as one piece and does not
//!    bulge at the wrist when the hand turns. A metal vertex that mostly
//!    follows the head follows the head alone, so a helmet does not bend
//!    with the neck.
//! 5. The meshes are carried from the fitted skeleton back onto the KOTOR
//!    skeleton, as posing the fitted bones back to their rest would carry
//!    them. The written skeleton is the KOTOR body's own.
//!
//! A body whose head is a model of its own, such as a party member's or
//! the player's (`p_carthbb`, `pmbbm`), is refused (`separate_head`). A
//! head model, such as Carth's `p_carthh`, is rigged as a body is, scaled
//! to the head's height, with no arm to fit (`is_head`). The rigged head is
//! hung at a body's `headhook` as the game's own heads are.

use std::collections::BTreeSet;
use std::path::Path;

use asset_odyssey::model::{Matrix, ModelIr};
use glam::{Mat4, Quat, Vec3};

use crate::fbx::{Rig, RigMesh};
use crate::project::ModelProject;

/// How the rig finds each vertex's weights.
#[derive(Debug, Clone, Copy)]
pub enum Weigher<'a> {
    /// Blender's automatic weights, from Blender run with no window
    /// (`Blender`, its program). A vertex Blender leaves without a weight
    /// is weighed as `Own` weighs it.
    Blender(&'a Path),
    /// kjk's own weights, by each vertex's distance to the bones.
    Own,
}

/// What the rig did, for the panel to say.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Said {
    /// The KOTOR body rigged on.
    pub body: String,
    /// The scale that gave the meshes the body's height.
    pub scale: f32,
    /// The height the meshes now have (meters).
    pub height: f32,
    /// How far each upper arm bone was turned to fit the arms, right then
    /// left (degrees), or none where the body has no such bone.
    pub arms: [Option<f32>; 2],
    /// Whether the weights came from Blender.
    pub blender: bool,
    /// How many vertices Blender left without a weight, which kjk weighed.
    pub own_weighed: usize,
    /// How many metal vertices were made to follow a forearm alone.
    pub rigid: usize,
    /// How many vertices the meshes have, all of them weighted.
    pub vertices: usize,
    /// How many joints the creator fitted by hand (`JointFit`).
    pub hand_fitted: usize,
    /// Whether the KOTOR model rigged on is a head (`is_head`).
    pub head: bool,
}

impl Said {
    /// What the rig did, in sentences.
    pub fn text(&self) -> String {
        let kind = if self.head { "head" } else { "body" };
        let mut said = format!(
            "Rigged on {}. The model was scaled by {:.3} to the {kind}'s height of {:.2} m.",
            self.body, self.scale, self.height
        );
        match self.arms {
            _ if self.head => {}
            [Some(right), Some(left)] if right < LEAST_TURN && left < LEAST_TURN => said
                .push_str(" The arms lay along the arm bones already, so no arm bone was turned."),
            [Some(right), Some(left)] => said.push_str(&format!(
                " The arm bones were fitted to its arms: the right by {right:.1} degrees and the \
                 left by {left:.1} degrees."
            )),
            _ => said.push_str(" The body has no upper arm bones, so no arm was fitted."),
        }
        match self.hand_fitted {
            0 => {}
            1 => said.push_str(" 1 joint was fitted by hand."),
            count => said.push_str(&format!(" {count} joints were fitted by hand.")),
        }
        if self.blender {
            said.push_str(" The weights are Blender's automatic weights.");
            if self.own_weighed > 0 {
                said.push_str(&format!(
                    " Blender left {} vertices without a weight, and kjk weighed them by their \
                     distance to the bones.",
                    self.own_weighed
                ));
            }
        } else {
            said.push_str(
                " Blender was not found, so kjk weighed each vertex by its distance to the \
                 bones. These weights are rougher than Blender's.",
            );
        }
        if self.rigid > 0 {
            said.push_str(&format!(
                " {} metal vertices follow a forearm or the head alone, so the forearm plates and a helmet stay rigid.",
                self.rigid
            ));
        }
        said.push_str(&format!(" All {} vertices are weighted.", self.vertices));
        said
    }
}

/// The upper arm bones the rig fits, right then left, with the side each
/// is on (+X for the right).
const ARMS: [(&str, f32); 2] = [("rbicep_g", 1.0), ("lbicep_g", -1.0)];
/// A turn of an arm bone smaller than this (degrees) is left out.
const LEAST_TURN: f32 = 0.5;
/// A turn of an arm bone larger than this (degrees) is not trusted: the
/// model's arms are not where a body's arms are, so they are not fitted.
const MOST_TURN: f32 = 40.0;
/// How far up an arm, from its end, the arm's tip is found, as a share of
/// the body's height (12 cm on a body of 1.81 m).
const TIP_SHARE: f32 = 0.066;
/// The most bones a vertex follows, as a KOTOR skin mesh has.
const MOST_BONES: usize = 4;
/// The node a body with a separate head hangs that head at.
const HEAD_HOOK: &str = "headhook";

/// Whether `model` is a KOTOR head model, such as Carth's `p_carthh`: a
/// skin with weight on the head's bone, no `headhook` to hang a head at,
/// and no arms. The game hangs it at a body's `headhook`.
pub fn is_head(model: &ModelIr) -> bool {
    let named =
        |name: &str| (model.nodes.iter()).position(|node| node.name.eq_ignore_ascii_case(name));
    let weighted_head = named(HEAD).is_some_and(|head| {
        (model.meshes.iter().filter_map(|mesh| mesh.skin.as_ref())).any(|skin| {
            (skin.vertex_joints.iter().zip(&skin.vertex_weights)).any(|(joints, weights)| {
                (0..4).any(|slot| {
                    weights[slot] > 0.0 && skin.joints.get(usize::from(joints[slot])) == Some(&head)
                })
            })
        })
    });
    weighted_head && named(HEAD_HOOK).is_none() && named(ARMS[0].0).is_none()
}

/// Why a body with a separate head model is not rigged.
pub fn separate_head(body: &str) -> String {
    format!(
        "{body} has a separate head model, which the game hangs at the body's headhook node. \
         A model with its own head would show two heads on it, and the rig would scale it to \
         the body's height without a head. Rig on a body whose own meshes include the head, \
         such as K1's n_sithsoldier. Bodies with a separate head cannot be rigged yet."
    )
}

/// The head's bone, which a metal helmet follows alone, and the bones of
/// the neck it takes their weight from.
const HEAD: &str = "head_g";
const NECK: [&str; 3] = ["necklwr_g", "neck_g", "hturn_g"];
/// Below this share of the metallic map's whitest, a texel is not metal.
const METAL: f32 = 0.5;

/// Files, each its name and its bytes.
pub type Files = Vec<(String, Vec<u8>)>;
/// For each mesh and each of its vertices, its bones and their weights.
type Weights = Vec<Vec<Vec<(usize, f32)>>>;
/// A mesh's vertices and normals, where the rig places them.
type Placed = (Vec<Vec3>, Vec<Vec3>);

/// A matrix the games keep, rows first, as glam's.
fn mat(m: &Matrix) -> Mat4 {
    Mat4::from_cols_array_2d(&[0, 1, 2, 3].map(|column| [0, 1, 2, 3].map(|row| m[row][column])))
}

/// The low and high corners of `points`.
fn bounds<'a>(points: impl Iterator<Item = &'a Vec3>) -> Option<(Vec3, Vec3)> {
    points.fold(None, |box_, point| match box_ {
        None => Some((*point, *point)),
        Some((low, high)) => Some((low.min(*point), high.max(*point))),
    })
}

/// The middle of each arm's tip, right then left: the points within
/// `band` of the farthest out on that side (±X).
fn tips(points: &[Vec3], band: f32) -> [Option<Vec3>; 2] {
    ARMS.map(|(_, side)| {
        let far = points
            .iter()
            .map(|point| point.x * side)
            .fold(f32::MIN, f32::max);
        let tip: Vec<&Vec3> = (points.iter())
            .filter(|point| point.x * side > far - band)
            .collect();
        (!tip.is_empty()).then(|| tip.iter().copied().sum::<Vec3>() / tip.len() as f32)
    })
}

/// The places of a skeleton's `nodes` (`worlds`, in the skeleton's space)
/// with the joints `fits` names fitted: each turned, scaled and moved about
/// where it stands, with every node under it carried along. A node comes
/// after its parent, so a joint is fitted where the fits above it put it.
/// A fit that names no node is left out.
pub fn fitted_worlds(
    nodes: &[asset_odyssey::model::NodeIr],
    worlds: &[Mat4],
    fits: &[crate::project::JointFit],
) -> Vec<Mat4> {
    let mut worlds = worlds.to_vec();
    let under = |node: usize, top: usize| {
        let mut at = Some(node);
        while let Some(index) = at {
            if index == top {
                return true;
            }
            at = nodes.get(index).and_then(|node| node.parent);
        }
        false
    };
    for (index, node) in nodes.iter().enumerate() {
        let Some(fit) = (fits.iter())
            .find(|fit| fit.joint.eq_ignore_ascii_case(&node.name))
            .filter(|fit| !fit.is_none())
        else {
            continue;
        };
        let Some(at) = worlds.get(index).map(|world| world.w_axis.truncate()) else {
            continue;
        };
        let change = Mat4::from_translation(at + Vec3::from_array(fit.offset))
            * Mat4::from_quat(Quat::from_array(fit.turn).normalize())
            * Mat4::from_scale(Vec3::splat(fit.scale.max(0.001)))
            * Mat4::from_translation(-at);
        for other in index..nodes.len().min(worlds.len()) {
            if under(other, index) {
                worlds[other] = change * worlds[other];
            }
        }
    }
    worlds
}

/// The distance from `point` to the segment from `a` to `b`.
fn to_segment(point: Vec3, (a, b): (Vec3, Vec3)) -> f32 {
    let along = b - a;
    let length = along.length_squared();
    let share = if length > 0.0 {
        ((point - a).dot(along) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    point.distance(a + along * share)
}

/// kjk's own weights for `point`: the `MOST_BONES` bones nearest to it,
/// each by the distance to its segments (`segments`, a bone and the
/// segment from its joint to a child's), weighed by the inverse of the
/// distance to the fourth power and made to add up to one.
fn own_weights(point: Vec3, segments: &[(usize, Vec3, Vec3)]) -> Vec<(usize, f32)> {
    let mut nearest: Vec<(usize, f32)> = Vec::new();
    for &(bone, a, b) in segments {
        let distance = to_segment(point, (a, b));
        match nearest.iter_mut().find(|(known, _)| *known == bone) {
            Some(found) => found.1 = found.1.min(distance),
            None => nearest.push((bone, distance)),
        }
    }
    nearest.sort_by(|a, b| a.1.total_cmp(&b.1));
    nearest.truncate(MOST_BONES);
    let weights: Vec<(usize, f32)> = (nearest.iter())
        .map(|&(bone, distance)| (bone, 1.0 / (distance + 0.005).powi(4)))
        .collect();
    normalized(weights)
}

/// How many times kjk's own weights are smoothed over the mesh's surface
/// (`smoothed_own_weights`).
const SMOOTHING: usize = 6;

/// kjk's own weights for each of a mesh's vertices (`positions`, with its
/// `triangles`), smoothed over its surface: each vertex first takes its
/// nearest bones (`own_weights`), then `SMOOTHING` times each takes half of
/// its own weights and half of its neighbors' average. Vertices at one
/// place are taken as one, so the weights pass over a seam. This keeps a
/// part from following another bone than the part beside it, as nearest
/// bones alone make it do.
fn smoothed_own_weights(
    positions: &[Vec3],
    triangles: &[[u32; 3]],
    segments: &[(usize, Vec3, Vec3)],
) -> Vec<Vec<(usize, f32)>> {
    let mut first_at: std::collections::HashMap<[u32; 3], usize> = std::collections::HashMap::new();
    let mut one_of = Vec::with_capacity(positions.len());
    let mut points: Vec<Vec3> = Vec::new();
    for point in positions {
        let index = *first_at
            .entry(point.to_array().map(f32::to_bits))
            .or_insert_with(|| {
                points.push(*point);
                points.len() - 1
            });
        one_of.push(index);
    }
    let mut neighbors: Vec<Vec<usize>> = vec![Vec::new(); points.len()];
    for corners in triangles {
        let [a, b, c] = corners.map(|corner| one_of.get(corner as usize).copied());
        let (Some(a), Some(b), Some(c)) = (a, b, c) else {
            continue;
        };
        for (from, to) in [(a, b), (b, c), (c, a), (b, a), (c, b), (a, c)] {
            if from != to && !neighbors[from].contains(&to) {
                neighbors[from].push(to);
            }
        }
    }
    let mut weights: Vec<Vec<(usize, f32)>> = (points.iter())
        .map(|point| own_weights(*point, segments))
        .collect();
    for _ in 0..SMOOTHING {
        weights = (0..points.len())
            .map(|vertex| {
                let around = &neighbors[vertex];
                if around.is_empty() {
                    return weights[vertex].clone();
                }
                let mut sum: Vec<(usize, f32)> = (weights[vertex].iter())
                    .map(|&(bone, weight)| (bone, weight * 0.5))
                    .collect();
                let share = 0.5 / around.len() as f32;
                for &other in around {
                    for &(bone, weight) in &weights[other] {
                        match sum.iter_mut().find(|(known, _)| *known == bone) {
                            Some(found) => found.1 += weight * share,
                            None => sum.push((bone, weight * share)),
                        }
                    }
                }
                normalized(sum)
            })
            .collect();
    }
    one_of.iter().map(|&index| weights[index].clone()).collect()
}

/// `weights` cut to the `MOST_BONES` largest and made to add up to one.
fn normalized(mut weights: Vec<(usize, f32)>) -> Vec<(usize, f32)> {
    weights.retain(|(_, weight)| *weight > 0.0);
    weights.sort_by(|a, b| b.1.total_cmp(&a.1));
    weights.truncate(MOST_BONES);
    let total: f32 = weights.iter().map(|(_, weight)| weight).sum();
    if total > 0.0 {
        for (_, weight) in &mut weights {
            *weight /= total;
        }
    }
    weights
}

/// The project's meshes bound to `body`'s skeleton, written as FBX with
/// their textures and maps (`fbx::project_files_with`), and what the rig
/// did. `weigher` says where the weights come from, and `work` is a folder
/// for Blender's files, made if it is missing.
pub fn rigged_files(
    project: &ModelProject,
    body: &ModelIr,
    weigher: Weigher,
    work: &Path,
) -> Result<(Files, Said), String> {
    let source = project.source_path();
    let imported = crate::import(&source)?;
    let model = &imported.model;
    let adjust = &project.adjust;
    if model.meshes.is_empty() {
        return Err("the model has no mesh to rig".into());
    }

    // The meshes as the viewer shows them.
    let mut meshes: Vec<(Vec<Vec3>, Vec<Vec3>)> = (model.meshes.iter())
        .map(|mesh| {
            let world = model.nodes.get(mesh.node).map(|node| node.world);
            let positions = (mesh.positions.iter())
                .map(|point| {
                    let point = (world.as_ref())
                        .map_or(*point, |world| crate::export::through(world, *point));
                    Vec3::from_array(adjust.apply(point))
                })
                .collect();
            let normals = (mesh.normals.iter())
                .map(|normal| {
                    let normal = (world.as_ref()).map_or(*normal, |world| {
                        crate::export::through_direction(world, *normal)
                    });
                    Vec3::from_array(adjust.turned(normal)).normalize_or(Vec3::Z)
                })
                .collect();
            (positions, normals)
        })
        .collect();

    // The body's skeleton: every node but the model's own and those that
    // only hold one of its meshes.
    let rest: Vec<Mat4> = body.nodes.iter().map(|node| mat(&node.world)).collect();
    let mesh_nodes: BTreeSet<usize> = body.meshes.iter().map(|mesh| mesh.node).collect();
    let has_children = |index: usize| body.nodes.iter().any(|node| node.parent == Some(index));
    let kept: Vec<usize> = (1..body.nodes.len())
        .filter(|&index| !mesh_nodes.contains(&index) || has_children(index))
        .collect();
    // The bones: each node a skin moves, and each node above one.
    let mut bone = vec![false; body.nodes.len()];
    let mut weighted = BTreeSet::new();
    for skin in body.meshes.iter().filter_map(|mesh| mesh.skin.as_ref()) {
        for (vertex, joints) in skin.vertex_joints.iter().enumerate() {
            for (slot, &joint) in joints.iter().enumerate() {
                let weight = skin.vertex_weights.get(vertex).map_or(0.0, |w| w[slot]);
                if weight > 0.0
                    && let Some(&node) = skin.joints.get(usize::from(joint))
                {
                    weighted.insert(node);
                }
            }
        }
        for &joint in &skin.joints {
            let mut at = Some(joint);
            while let Some(node) = at.filter(|&node| node != 0 && !bone[node]) {
                bone[node] = true;
                at = body.nodes[node].parent;
            }
        }
    }
    if weighted.is_empty() {
        return Err(format!(
            "{}: the body has no skin to take its bones from",
            body.name
        ));
    }
    // A body whose head is a model of its own: its skin has no weight on
    // the head's bone, and the game hangs the head at its `headhook`.
    let head_hangs = (body.nodes.iter()).any(|node| node.name.eq_ignore_ascii_case(HEAD_HOOK));
    let head_weighted =
        (weighted.iter()).any(|&node| body.nodes[node].name.eq_ignore_ascii_case(HEAD));
    if head_hangs && !head_weighted {
        return Err(separate_head(&body.name));
    }

    // 1. The body's height.
    let body_points: Vec<Vec3> = (body.meshes.iter())
        .flat_map(|mesh| {
            let place = rest.get(mesh.node).copied().unwrap_or(Mat4::IDENTITY);
            (mesh.positions.iter())
                .map(move |point| place.transform_point3(Vec3::from_array(*point)))
        })
        .collect();
    let (body_low, body_high) = bounds(body_points.iter()).ok_or("the body has no vertices")?;
    let (low, high) = bounds(meshes.iter().flat_map(|(positions, _)| positions))
        .ok_or("the model has no vertices")?;
    let height = body_high.z - body_low.z;
    if high.z - low.z <= 0.0 || height <= 0.0 {
        return Err("the model or the body has no height".into());
    }
    let scale = height / (high.z - low.z);
    let from = Vec3::new((low.x + high.x) / 2.0, (low.y + high.y) / 2.0, low.z);
    let to = Vec3::new(
        (body_low.x + body_high.x) / 2.0,
        (body_low.y + body_high.y) / 2.0,
        body_low.z,
    );
    for (positions, _) in &mut meshes {
        for point in positions.iter_mut() {
            *point = to + (*point - from) * scale;
        }
    }

    // 2. The arm bones fitted to the model's arms.
    let band = TIP_SHARE * height;
    let points: Vec<Vec3> = meshes
        .iter()
        .flat_map(|(positions, _)| positions.clone())
        .collect();
    let (body_tips, model_tips) = (tips(&body_points, band), tips(&points, band));
    let mut fitted = rest.clone();
    let mut arms = [None, None];
    let under = |node: usize, top: usize| {
        let mut at = Some(node);
        while let Some(index) = at {
            if index == top {
                return true;
            }
            at = body.nodes[index].parent;
        }
        false
    };
    for (side, (name, _)) in ARMS.iter().enumerate() {
        let Some(arm) = (body.nodes.iter()).position(|node| node.name.eq_ignore_ascii_case(name))
        else {
            continue;
        };
        let (Some(body_tip), Some(model_tip)) = (body_tips[side], model_tips[side]) else {
            continue;
        };
        let shoulder = rest[arm].w_axis.truncate();
        let turn = Quat::from_rotation_arc(
            (body_tip - shoulder).normalize_or(Vec3::NEG_Z),
            (model_tip - shoulder).normalize_or(Vec3::NEG_Z),
        );
        let degrees = turn.angle_between(Quat::IDENTITY).to_degrees();
        arms[side] = Some(0.0);
        if !(LEAST_TURN..=MOST_TURN).contains(&degrees) {
            continue;
        }
        arms[side] = Some(degrees);
        let about = Mat4::from_translation(shoulder)
            * Mat4::from_quat(turn)
            * Mat4::from_translation(-shoulder);
        for node in 0..body.nodes.len() {
            if under(node, arm) {
                fitted[node] = about * rest[node];
            }
        }
    }

    // The joints the creator fitted by hand, after the arms.
    let fitted = fitted_worlds(&body.nodes, &fitted, &project.fits);
    let hand_fitted = (project.fits.iter())
        .filter(|fit| !fit.is_none())
        .filter(|fit| (body.nodes.iter()).any(|node| node.name.eq_ignore_ascii_case(&fit.joint)))
        .count();

    // 3. The weights, on the fitted skeleton.
    let mut segments: Vec<(usize, Vec3, Vec3)> = Vec::new();
    for &node in &weighted {
        let head = fitted[node].w_axis.truncate();
        let children: Vec<usize> = (0..body.nodes.len())
            .filter(|&child| body.nodes[child].parent == Some(node) && bone[child])
            .collect();
        if children.is_empty() {
            // A bone at the end of a chain (the head, a finger's tip, the
            // toes) reaches on past its joint as far as the bone before it
            // reaches, the same way. The nearest bone above it at another
            // place is the bone before it.
            let mut above = body.nodes[node].parent;
            let mut end = head;
            while let Some(index) = above {
                let at = fitted[index].w_axis.truncate();
                if at.distance(head) > 0.001 {
                    end = head + (head - at);
                    break;
                }
                above = body.nodes[index].parent;
            }
            segments.push((node, head, end));
        }
        for child in children {
            segments.push((node, head, fitted[child].w_axis.truncate()));
        }
    }
    let mut weights: Vec<Vec<Vec<(usize, f32)>>> = Vec::new();
    let mut own_weighed = 0;
    let from_blender = match weigher {
        Weigher::Blender(blender) => {
            let triangles: Vec<Vec<[u32; 3]>> = (model.meshes.iter())
                .map(|mesh| mesh.indices.as_chunks::<3>().0.to_vec())
                .collect();
            Some(blender_weights(
                blender,
                (body, &kept, &fitted, &bone, &weighted),
                (&meshes, &triangles),
                work,
            )?)
        }
        Weigher::Own => None,
    };
    let own_smoothed: Vec<Vec<Vec<(usize, f32)>>> = match from_blender {
        Some(_) => Vec::new(),
        None => (meshes.iter().zip(&model.meshes))
            .map(|((positions, _), mesh)| {
                smoothed_own_weights(positions, mesh.indices.as_chunks::<3>().0, &segments)
            })
            .collect(),
    };
    for (at, (positions, _)) in meshes.iter().enumerate() {
        let mut of_mesh = Vec::with_capacity(positions.len());
        for (vertex, point) in positions.iter().enumerate() {
            if let Some(found) = own_smoothed.get(at).and_then(|mesh| mesh.get(vertex)) {
                of_mesh.push(found.clone());
                continue;
            }
            let given = (from_blender.as_ref())
                .and_then(|all| all.get(at))
                .and_then(|mesh| mesh.get(vertex))
                .map(|found| normalized(found.clone()))
                .filter(|found| !found.is_empty());
            of_mesh.push(match given {
                Some(found) => found,
                None => {
                    own_weighed += 1;
                    own_weights(*point, &segments)
                }
            });
        }
        weights.push(of_mesh);
    }
    if from_blender.is_none() {
        own_weighed = 0;
    }

    // 4. Metal is rigid on the forearms.
    let maps = crate::map_images(&source)?;
    let named =
        |name: &str| (body.nodes.iter()).position(|node| node.name.eq_ignore_ascii_case(name));
    let mut rigid = 0;
    for (at, mesh) in model.meshes.iter().enumerate() {
        let key = mesh.texture.clone().unwrap_or_else(String::new);
        let Some(facts) = (imported.materials.iter())
            .find(|material| material.drawn.as_deref() == Some(key.as_str()))
        else {
            continue;
        };
        let Some(map) = (maps.iter())
            .find(|map| map.material == facts.name && map.kind == crate::MapKind::Metallic)
        else {
            continue;
        };
        let image = image::load_from_memory(&map.bytes)
            .map_err(|error| format!("{}: {error}", map.property))?
            .to_luma8();
        let (width, height) = image.dimensions();
        for (vertex, place) in mesh.uv1.iter().enumerate() {
            let x = ((place[0].rem_euclid(1.0) * width as f32) as u32).min(width.saturating_sub(1));
            let y =
                ((place[1].rem_euclid(1.0) * height as f32) as u32).min(height.saturating_sub(1));
            if f32::from(image.get_pixel(x, y).0[0]) / 255.0 <= METAL {
                continue;
            }
            let Some(found) = weights[at].get_mut(vertex) else {
                continue;
            };
            let Some(&(top, _)) = found.first() else {
                continue;
            };
            let top_name = body.nodes[top].name.to_ascii_lowercase();
            // The bone the metal follows alone, and the bones it takes
            // their weight from: a forearm's plate from its arm, a helmet
            // from the neck.
            let (holder, from): (&str, Vec<String>) = if top_name == HEAD {
                (HEAD, NECK.iter().map(|name| name.to_string()).collect())
            } else if top_name.ends_with("forearm_g") || top_name.ends_with("hand_g") {
                let side = &top_name[..1];
                (
                    if side == "r" {
                        "rforearm_g"
                    } else {
                        "lforearm_g"
                    },
                    (["bicep_g", "bicepl_g", "forearm_g", "hand_g"].iter())
                        .map(|part| format!("{side}{part}"))
                        .collect(),
                )
            } else {
                continue;
            };
            let Some(holder) = named(holder) else {
                continue;
            };
            let part: Vec<usize> = (from.iter())
                .filter_map(|name| named(name))
                .chain([holder])
                .collect();
            let share: f32 = (found.iter())
                .filter(|(node, _)| part.contains(node))
                .map(|(_, weight)| weight)
                .sum();
            found.retain(|(node, _)| !part.contains(node));
            found.push((holder, share));
            *found = normalized(found.clone());
            rigid += 1;
        }
    }

    // 5. Back onto the KOTOR skeleton.
    let back: Vec<Mat4> = (rest.iter().zip(&fitted))
        .map(|(rest, fitted)| *rest * fitted.inverse())
        .collect();
    for ((positions, normals), of_mesh) in meshes.iter_mut().zip(&weights) {
        for (vertex, found) in of_mesh.iter().enumerate() {
            let carry: Mat4 =
                (found.iter()).fold(Mat4::ZERO, |sum, &(node, weight)| sum + back[node] * weight);
            if let Some(point) = positions.get_mut(vertex) {
                *point = carry.transform_point3(*point);
            }
            if let Some(normal) = normals.get_mut(vertex) {
                *normal = carry.transform_vector3(*normal).normalize_or(Vec3::Z);
            }
        }
    }

    // The skeleton and the skin, written.
    let number = |index: usize| kept.iter().position(|&known| known == index);
    let nodes = (kept.iter())
        .map(|&index| {
            let node = &body.nodes[index];
            let parent = node.parent.and_then(number);
            (node.name.clone(), parent, node.translation, node.rotation)
        })
        .collect();
    let mut vertices = 0;
    let rig_meshes = (meshes.iter().zip(&weights))
        .map(|((positions, normals), of_mesh)| {
            vertices += positions.len();
            let mut skin: Vec<(usize, Vec<(u32, f32)>)> = Vec::new();
            for (vertex, found) in of_mesh.iter().enumerate() {
                for &(node, weight) in found {
                    let Some(at) = number(node) else {
                        continue;
                    };
                    match skin.iter_mut().find(|(known, _)| *known == at) {
                        Some((_, moved)) => moved.push((vertex as u32, weight)),
                        None => skin.push((at, vec![(vertex as u32, weight)])),
                    }
                }
            }
            RigMesh {
                positions: positions.iter().map(|point| point.to_array()).collect(),
                normals: normals.iter().map(|normal| normal.to_array()).collect(),
                skin,
            }
        })
        .collect();
    let rig = Rig {
        nodes,
        supermodel: body.supermodel.clone(),
        animation_root: crate::fbx::animation_root_name(body),
        meshes: rig_meshes,
    };
    let files = crate::fbx::project_files_with(project, Some(&rig))?;
    let said = Said {
        body: body.name.clone(),
        scale,
        height,
        arms,
        blender: from_blender.is_some(),
        own_weighed,
        rigid,
        vertices,
        hand_fitted,
        head: is_head(body),
    };
    Ok((files, said))
}

/// The name a mesh is given in the FBX file Blender weighs.
fn blender_mesh(number: usize) -> String {
    format!("rig_mesh{number}")
}

/// The Python program Blender runs to weigh the meshes: it imports the FBX
/// file at `fbx`, lets only the bones named in `deforming` move the
/// meshes, binds each mesh to the armature with automatic weights, and
/// writes the weights into `out`. For each mesh a line `o NAME COUNT`, then
/// a line for each vertex of its bones and weights, each a name and a
/// number, separated by spaces.
fn blender_script(fbx: &Path, out: &Path, deforming: &[String]) -> Result<String, String> {
    let names: Vec<String> = deforming.iter().map(|name| format!("{name:?}")).collect();
    let lines = [
        format!("deforming = set([{}])", names.join(", ")),
        "armature = next(o for o in bpy.context.scene.objects if o.type == 'ARMATURE')".into(),
        "for bone in armature.data.bones:".into(),
        "    bone.use_deform = bone.name in deforming".into(),
        "meshes = sorted((o for o in bpy.context.scene.objects if o.type == 'MESH'), key=lambda o: o.name)".into(),
        "bpy.ops.object.select_all(action='DESELECT')".into(),
        "for o in meshes:".into(),
        "    for m in list(o.modifiers):".into(),
        "        if m.type == 'ARMATURE':".into(),
        "            o.modifiers.remove(m)".into(),
        "    o.vertex_groups.clear()".into(),
        "    matrix = o.matrix_world.copy()".into(),
        "    o.parent = None".into(),
        "    o.matrix_world = matrix".into(),
        "    o.select_set(True)".into(),
        "armature.select_set(True)".into(),
        "bpy.context.view_layer.objects.active = armature".into(),
        "bpy.ops.object.parent_set(type='ARMATURE_AUTO')".into(),
        format!("with open({}, 'w', encoding='utf-8') as f:", crate::blender::python_path(out)?),
        "    for o in meshes:".into(),
        "        names = {g.index: g.name for g in o.vertex_groups}".into(),
        "        f.write('o %s %d\\n' % (o.name, len(o.data.vertices)))".into(),
        "        for v in o.data.vertices:".into(),
        "            f.write(' '.join('%s %.6f' % (names[g.group], g.weight) for g in v.groups if g.weight > 0) + '\\n')".into(),
    ];
    Ok(format!(
        "{}{}\n",
        crate::blender::import_script(fbx)?,
        lines.join("\n")
    ))
}

/// Blender's automatic weights for `meshes` (each its vertices and
/// normals, with its `triangles`) on the fitted skeleton: for each mesh and
/// each vertex, the bones (indices of `body`'s nodes) and their weights.
/// The skeleton is `kept`'s nodes of `body` at their `fitted` places, the
/// bones those `bone` marks, and only those in `weighted` move the meshes.
/// Blender is run with no window on an FBX file kjk writes into `work`.
fn blender_weights(
    blender: &Path,
    (body, kept, fitted, bone, weighted): (&ModelIr, &[usize], &[Mat4], &[bool], &BTreeSet<usize>),
    (meshes, triangles): (&[Placed], &[Vec<[u32; 3]>]),
    work: &Path,
) -> Result<Weights, String> {
    use crate::fbx::{Material, Mesh, Node, Scene};
    std::fs::create_dir_all(work).map_err(|error| format!("{}: {error}", work.display()))?;
    let mut scene = Scene::default();
    scene.nodes.push(Node {
        name: "rig".to_string(),
        parent: None,
        translation: [0.0; 3],
        rotation: [0.0, 0.0, 0.0, 1.0],
        mesh: None,
        custom: Vec::new(),
        bone: false,
    });
    let number = |index: usize| {
        kept.iter()
            .position(|&known| known == index)
            .map(|at| at + 1)
    };
    for &index in kept {
        let node = &body.nodes[index];
        let parent = node.parent.and_then(number);
        // From each joint's fitted place and turn, without a scale: a
        // scaled joint puts the joints under it farther away, and they
        // stand there.
        let placed = |world: &Mat4| {
            let (_, turn, place) = world.to_scale_rotation_translation();
            (place, turn.normalize())
        };
        let (place, turn) = placed(&fitted[index]);
        let (above_place, above_turn) = (node.parent)
            .filter(|_| parent.is_some())
            .map_or((Vec3::ZERO, Quat::IDENTITY), |above| placed(&fitted[above]));
        let back = above_turn.inverse();
        scene.nodes.push(Node {
            name: node.name.clone(),
            parent: Some(parent.unwrap_or(0)),
            translation: (back * (place - above_place)).to_array(),
            rotation: (back * turn).normalize().to_array(),
            mesh: None,
            custom: Vec::new(),
            bone: bone[index],
        });
    }
    // Every vertex is bound to one bone at first, so Blender reads the
    // bones as an armature. Blender's own weights then take its place.
    let first = (weighted.iter())
        .find_map(|&node| number(node))
        .ok_or("no bone has weight")?;
    scene.materials.push(Material {
        name: "rig".to_string(),
        color: [1.0; 3],
        maps: Vec::new(),
    });
    // Each mesh with its vertices at one place made one, as Blender reads
    // a model: kjk's import splits a vertex where its texture places or
    // normals differ, and Blender's automatic weights find no solution for
    // the loose pieces that leaves. `welded[mesh][vertex]` is the one each
    // vertex became.
    let mut welded: Vec<Vec<usize>> = Vec::new();
    for (at, ((positions, normals), triangles)) in meshes.iter().zip(triangles).enumerate() {
        let mut first_at: std::collections::HashMap<[u32; 3], usize> =
            std::collections::HashMap::new();
        let mut one_of = Vec::with_capacity(positions.len());
        let mut points: Vec<[f32; 3]> = Vec::new();
        let mut turned: Vec<[f32; 3]> = Vec::new();
        for (point, normal) in positions.iter().zip(normals) {
            let index = *first_at
                .entry(point.to_array().map(f32::to_bits))
                .or_insert_with(|| {
                    points.push(point.to_array());
                    turned.push(normal.to_array());
                    points.len() - 1
                });
            one_of.push(index);
        }
        let faces: Vec<[u32; 3]> = (triangles.iter())
            .map(|corners| corners.map(|corner| one_of[corner as usize] as u32))
            .filter(|[a, b, c]| a != b && b != c && a != c)
            .collect();
        let count = points.len();
        welded.push(one_of);
        scene.nodes.push(Node {
            name: blender_mesh(at),
            parent: Some(0),
            translation: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            mesh: Some(Mesh {
                positions: points,
                normals: turned,
                uv: vec![[0.0; 2]; count],
                uv2: Vec::new(),
                triangles: faces,
                material: 0,
                skin: vec![(
                    first,
                    (0..count as u32).map(|vertex| (vertex, 1.0)).collect(),
                )],
            }),
            custom: Vec::new(),
            bone: false,
        });
    }
    let fbx = work.join("rig.fbx");
    let out = work.join("weights.txt");
    std::fs::write(&fbx, scene.fbx()).map_err(|error| format!("{}: {error}", fbx.display()))?;
    let _ = std::fs::remove_file(&out);
    let deforming: Vec<String> = (weighted.iter())
        .map(|&node| body.nodes[node].name.clone())
        .collect();
    let script = blender_script(&fbx, &out, &deforming)?;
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
    let text = std::fs::read_to_string(&out).map_err(|_| {
        let said = String::from_utf8_lossy(&ran.stderr);
        let last: Vec<&str> = said.lines().rev().take(5).collect();
        format!(
            "Blender did not weigh the model: {}",
            last.into_iter().rev().collect::<Vec<_>>().join(" | ")
        )
    })?;
    let node_of = |name: &str| (body.nodes.iter()).position(|node| node.name == name);
    let mut all: Vec<Vec<Vec<(usize, f32)>>> = vec![Vec::new(); meshes.len()];
    let mut current: Option<usize> = None;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("o ") {
            let name = rest.rsplit_once(' ').map_or(rest, |(name, _)| name);
            let base = name.split('.').next().unwrap_or(name);
            current = (0..meshes.len()).find(|&at| blender_mesh(at) == base);
            continue;
        }
        let Some(at) = current else {
            continue;
        };
        let words: Vec<&str> = line.split_whitespace().collect();
        let found = (words.chunks(2))
            .filter_map(|pair| match pair {
                [name, weight] => Some((node_of(name)?, weight.parse::<f32>().ok()?)),
                _ => None,
            })
            .collect();
        all[at].push(found);
    }
    let mut weights = Vec::with_capacity(meshes.len());
    for (at, one_of) in welded.iter().enumerate() {
        let count = one_of.iter().max().map_or(0, |most| most + 1);
        if all[at].len() != count {
            return Err(format!(
                "Blender weighed {} vertices of a mesh of {count}",
                all[at].len()
            ));
        }
        weights.push(one_of.iter().map(|&index| all[at][index].clone()).collect());
    }
    Ok(weights)
}

/// The rig's `files` (`rigged_files`) taken as `project`'s new source
/// (`ModelProject::take_new_source`): written into `folder` (made if it is
/// missing), read back to check the skin, and the old source kept in the
/// project's history. The project takes the hooks the new file marks. The
/// history folder's path from the project's folder.
pub fn take(
    project: &mut ModelProject,
    files: &[(String, Vec<u8>)],
    folder: &Path,
) -> Result<String, String> {
    std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let mut written = Vec::new();
    for (name, bytes) in files {
        let path = folder.join(name);
        std::fs::write(&path, bytes).map_err(|error| format!("{}: {error}", path.display()))?;
        written.push(path);
    }
    let (fbx, textures) = written.split_first().ok_or("the rig wrote no file")?;
    let imported = crate::import(fbx)?;
    if !crate::export::is_body(&imported.model) {
        return Err(format!(
            "{}: the rigged model read back has no skin",
            fbx.display()
        ));
    }
    project.take_new_source(fbx, textures, imported.hooks.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A joint fitted by hand carries the joints under it, and leaves the
    /// joints above it and beside it where they are. A fit of a joint below
    /// it is made where the first fit put that joint.
    #[test]
    fn a_fitted_joint_carries_the_joints_under_it() {
        use asset_odyssey::model::{IDENTITY, NodeIr};
        let node = |name: &str, parent: Option<usize>| NodeIr {
            name: name.to_string(),
            parent,
            translation: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            world: IDENTITY,
            animated: true,
        };
        let nodes = vec![
            node("root", None),
            node("arm", Some(0)),
            node("hand", Some(1)),
            node("other", Some(0)),
        ];
        let worlds = vec![
            Mat4::IDENTITY,
            Mat4::from_translation(Vec3::new(1.0, 0.0, 0.0)),
            Mat4::from_translation(Vec3::new(2.0, 0.0, 0.0)),
            Mat4::from_translation(Vec3::new(0.0, 1.0, 0.0)),
        ];
        let quarter = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let fits = vec![
            crate::project::JointFit {
                offset: [0.0, 0.0, 0.5],
                turn: quarter.to_array(),
                ..crate::project::JointFit::new("arm")
            },
            crate::project::JointFit {
                scale: 2.0,
                ..crate::project::JointFit::new("hand")
            },
        ];
        let fitted = fitted_worlds(&nodes, &worlds, &fits);
        let at = |index: usize| fitted[index].w_axis.truncate();
        assert!(at(0).distance(Vec3::ZERO) < 1e-5);
        assert!(at(1).distance(Vec3::new(1.0, 0.0, 0.5)) < 1e-5, "{}", at(1));
        // The hand, 1 m along X from the arm, is turned a quarter about Z
        // with it: 1 m along Y from the arm's new place.
        assert!(at(2).distance(Vec3::new(1.0, 1.0, 0.5)) < 1e-5, "{}", at(2));
        assert!(at(3).distance(Vec3::new(0.0, 1.0, 0.0)) < 1e-5);
        // The hand's own scale is about its own place, so it stays there.
        let (scale, _, _) = fitted[2].to_scale_rotation_translation();
        assert!((scale - Vec3::splat(2.0)).length() < 1e-5, "{scale}");
    }
}
