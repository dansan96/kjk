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
    /// Whether the fitted joints were kept where the fits put them
    /// (`ModelProject::keep_joints`).
    pub joints_kept: bool,
    /// Whether the KOTOR model rigged on is a head (`is_head`).
    pub head: bool,
    /// For a body with a separate head (`rigged_with_head`): how many
    /// triangles became the body and the head, and what became of the head.
    pub neck: Option<(usize, usize, HeadPart)>,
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
        if self.joints_kept && self.hand_fitted > 0 {
            said.push_str(
                " The fitted joints were kept where they were fitted, so the body keeps the \
                 model's proportions.",
            );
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
        match self.neck {
            Some((body, head, HeadPart::Keep)) => said.push_str(&format!(
                " The model was cut at the neck into {body} triangles of the body and {head} of \
                 the head. The head is left out, so the game's own head sits on the new body."
            )),
            Some((body, head, HeadPart::New)) => said.push_str(&format!(
                " The model was cut at the neck into {body} triangles of the body and {head} of \
                 the head. The head became a head model of its own."
            )),
            None => {}
        }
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
/// The plane of `head`'s neck ring, as the head hangs at `hook` (its place
/// on the body): a point on it, the way up from it, and the ring's points. The neck ring is
/// the lowest of the head's open edges, where the game's head meets the
/// body. The plane fits its points best. A head with no open edge at its
/// bottom gives a level plane at its lowest point.
fn neck_plane(head: &ModelIr, hook: Mat4) -> (Vec3, Vec3, Vec<Vec3>) {
    // The head's corners in the body's space, joined where they stand at
    // one place, and each edge with how many triangles use it.
    let key = |point: Vec3| (point * 1000.0).round().as_ivec3().to_array();
    let mut place_of: std::collections::HashMap<[i32; 3], Vec3> = std::collections::HashMap::new();
    let mut edges: std::collections::HashMap<([i32; 3], [i32; 3]), u32> =
        std::collections::HashMap::new();
    let mut lowest = f32::MAX;
    for mesh in &head.meshes {
        let place = hook * mat(&head.nodes[mesh.node].world);
        let points: Vec<Vec3> = (mesh.positions.iter())
            .map(|point| place.transform_point3(Vec3::from_array(*point)))
            .collect();
        for point in &points {
            lowest = lowest.min(point.z);
            place_of.insert(key(*point), *point);
        }
        for corners in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = corners.map(|corner| points.get(corner as usize).copied().map(key));
            let (Some(a), Some(b), Some(c)) = (a, b, c) else {
                continue;
            };
            for (from, to) in [(a, b), (b, c), (c, a)] {
                if from != to {
                    *edges.entry((from.min(to), from.max(to))).or_default() += 1;
                }
            }
        }
    }
    let level = (Vec3::new(0.0, 0.0, lowest), Vec3::Z, Vec::new());
    // The open edges, in rings of edges that touch.
    let open: Vec<([i32; 3], [i32; 3])> = (edges.iter())
        .filter(|(_, used)| **used == 1)
        .map(|(edge, _)| *edge)
        .collect();
    let mut ring_of: std::collections::HashMap<[i32; 3], usize> = std::collections::HashMap::new();
    let mut rings: Vec<Vec<[i32; 3]>> = Vec::new();
    for &(a, b) in &open {
        let (ra, rb) = (ring_of.get(&a).copied(), ring_of.get(&b).copied());
        match (ra, rb) {
            (None, None) => {
                rings.push(vec![a, b]);
                ring_of.insert(a, rings.len() - 1);
                ring_of.insert(b, rings.len() - 1);
            }
            (Some(ring), None) => {
                rings[ring].push(b);
                ring_of.insert(b, ring);
            }
            (None, Some(ring)) => {
                rings[ring].push(a);
                ring_of.insert(a, ring);
            }
            (Some(first), Some(second)) if first != second => {
                let moved = std::mem::take(&mut rings[second]);
                for point in &moved {
                    ring_of.insert(*point, first);
                }
                rings[first].extend(moved);
            }
            _ => {}
        }
    }
    let ring = (rings.iter())
        .filter(|ring| ring.len() >= 3)
        .map(|ring| {
            ring.iter()
                .filter_map(|point| place_of.get(point).copied())
                .collect::<Vec<Vec3>>()
        })
        .min_by(|a, b| {
            let mean = |ring: &Vec<Vec3>| {
                ring.iter().map(|point| point.z).sum::<f32>() / ring.len() as f32
            };
            mean(a).total_cmp(&mean(b))
        });
    let Some(ring) = ring else {
        return level;
    };
    // The plane z = a x + b y + d that fits the ring best, about its middle.
    let centre = ring.iter().copied().sum::<Vec3>() / ring.len() as f32;
    let (mut xx, mut xy, mut yy, mut xz, mut yz) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for point in &ring {
        let d = *point - centre;
        xx += d.x * d.x;
        xy += d.x * d.y;
        yy += d.y * d.y;
        xz += d.x * d.z;
        yz += d.y * d.z;
    }
    let det = xx * yy - xy * xy;
    if det.abs() < 1e-9 {
        return (centre, Vec3::Z, ring);
    }
    let a = (xz * yy - yz * xy) / det;
    let b = (yz * xx - xz * xy) / det;
    (centre, Vec3::new(-a, -b, 1.0).normalize_or(Vec3::Z), ring)
}

/// How far below the cut the body's neck is pulled in toward the game
/// head's neck ring (meters), the pull fading from all at the cut to none
/// there (`fit_to_ring`).
const NECK_BLEND: f32 = 0.06;
/// How far from the neck line's middle, as a share of the game head's neck
/// ring's reach, a piece of the model above the line still goes with the
/// head where the game's head stays.
const NECK_NEAR: f32 = 1.6;
/// How far outside the game head's neck ring the body's neck closes in to,
/// as a share of the ring's radius, so it does not poke through the head.
const NECK_ROOM: f32 = 1.03;

/// `point` of the body, below the neck's cut plane (`centre`, `up`), pulled
/// in toward the game head's neck `ring`, so its distance from the ring's
/// middle is no more than the ring's own that way, times `NECK_ROOM`. The
/// pull is all at the cut and fades to none `NECK_BLEND` below it, and it
/// is as strong as the share of the point's weight on the neck's and the
/// head's bones (`neckness`), twice over, so the neck's lining closes in
/// and the collar's plates keep their shape. A point above the cut, or
/// one already inside the ring, is left where it is.
fn fit_to_ring(point: Vec3, (centre, up, ring): (Vec3, Vec3, &[Vec3]), neckness: f32) -> Vec3 {
    let height = up.dot(point - centre);
    if ring.is_empty() || height > 1e-4 || height < -NECK_BLEND {
        return point;
    }
    let pull = (1.0 + height / NECK_BLEND).clamp(0.0, 1.0) * (neckness * 2.0).clamp(0.0, 1.0);
    if pull <= 0.0 {
        return point;
    }
    let flat = |at: Vec3| {
        let off = at - centre;
        off - up * up.dot(off)
    };
    let out = flat(point);
    let reach = out.length();
    let Some(way) = out.try_normalize() else {
        return point;
    };
    // The ring's reach the way the point lies: the ring point nearest to
    // that way.
    let Some(limit) = (ring.iter())
        .map(|at| flat(*at))
        .filter_map(|at| Some((at.try_normalize()?.dot(way), at.length())))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, length)| length * NECK_ROOM)
    else {
        return point;
    };
    if reach <= limit {
        return point;
    }
    point + way * ((limit - reach) * pull)
}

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
         the body's height without a head. Rig on it with the head it is worn with, such as \
         rig k1 p_carthbb with p_carthh keep, or on a body whose own meshes include the head, \
         such as K1's n_sithsoldier."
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

/// The places of `nodes` (as `rest` gives them, parents first) with each
/// joint where `fits` puts it. Each joint keeps the turn `rest` gives it,
/// and has no scale. A fit moves a joint and the joints under it, but here
/// it turns none of them. These are the places the rig writes when it keeps the fitted joints
/// (`ModelProject::keep_joints`). A body's clips set its joints' turns
/// each frame, but not their places, so the places are what a body keeps
/// of the fits in play.
pub fn kept_places(
    nodes: &[asset_odyssey::model::NodeIr],
    rest: &[Mat4],
    fits: &[crate::project::JointFit],
) -> Vec<Mat4> {
    let placed = fitted_worlds(nodes, rest, fits);
    (rest.iter().zip(&placed))
        .map(|(rest, placed)| {
            let (_, turn, _) = rest.to_scale_rotation_translation();
            Mat4::from_rotation_translation(turn, placed.w_axis.truncate())
        })
        .collect()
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
    let (rig, said) = rigged(project, body, weigher, work)?;
    let files = crate::fbx::project_files_with(project, Some(&rig))?;
    Ok((files, said))
}

/// The rig of `rigged_files`, before it is written: the skeleton, and each
/// mesh where the rig placed it with its weights.
pub fn rigged(
    project: &ModelProject,
    body: &ModelIr,
    weigher: Weigher,
    work: &Path,
) -> Result<(crate::fbx::Rig, Said), String> {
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

    // 5. Back onto the skeleton that is written. Without the joints kept,
    // that is the KOTOR body's skeleton, and both the arm fit and the fits
    // by hand are taken back. With them kept, only the automatic arm fit is
    // taken back. The mesh keeps the fits' moves, turns and scales, so it
    // still reaches the joints under a fitted one, which stand at their
    // kept places (`kept_places`).
    let target: Vec<Mat4> = match project.keep_joints {
        true => fitted_worlds(&body.nodes, &rest, &project.fits),
        false => rest.clone(),
    };
    let places: Vec<Mat4> = match project.keep_joints {
        true => kept_places(&body.nodes, &rest, &project.fits),
        false => rest.clone(),
    };
    let back: Vec<Mat4> = (target.iter().zip(&fitted))
        .map(|(target, fitted)| *target * fitted.inverse())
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
            // A kept joint stands where it was fitted, in its parent's
            // space. Its turn stays the KOTOR body's.
            let translation = match project.keep_joints {
                true => {
                    let above = node.parent.map_or(Mat4::IDENTITY, |parent| places[parent]);
                    (above.inverse() * places[index])
                        .w_axis
                        .truncate()
                        .to_array()
                }
                false => node.translation,
            };
            (node.name.clone(), parent, translation, node.rotation)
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
                triangles: None,
                added: Vec::new(),
            }
        })
        .collect();
    let rig = Rig {
        nodes,
        supermodel: body.supermodel.clone(),
        animation_root: crate::fbx::animation_root_name(body),
        meshes: rig_meshes,
    };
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
        joints_kept: project.keep_joints,
        head: is_head(body),
        neck: None,
    };
    Ok((rig, said))
}

/// What to do with a model's head when it is rigged on a body with a
/// separate head model (`rigged_with_head`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadPart {
    /// The model's head is left out, and the game's own head sits on the
    /// new body.
    Keep,
    /// The model's head becomes a head model of its own, rigged on the
    /// game's head.
    New,
}

/// A model rigged on a body with a separate head model, such as Carth's
/// `p_carthbb` with his head `p_carthh`: the body's files, the head's
/// files when `part` is `HeadPart::New`, and what the rig did.
///
/// The body and the head are joined into one skeleton first, the head at
/// the body's `headhook` (`joined`), and the model is rigged on it, so it
/// is scaled to the height of the body with its head on. Then the model is
/// cut at the neck (`cut_at_neck`): a triangle whose corners mostly follow
/// a bone the head's own meshes are weighted to is the head's. The body
/// part is written on the body's skeleton, and the head part on the
/// head's, in the head's own space, named `head_name`.
pub fn rigged_with_head(
    project: &ModelProject,
    (body, head): (&ModelIr, &ModelIr),
    (part, head_name): (HeadPart, &str),
    (weigher, work): (Weigher, &Path),
) -> Result<(Files, Option<Files>, Said), String> {
    // The cut at the neck builds both skeletons from the KOTOR joints, so
    // a body with a separate head cannot keep fitted joints yet.
    if project.keep_joints {
        return Err(format!(
            "{} is worn with a separate head, and such a body cannot keep its fitted joints \
             yet. Turn off Keep the fitted joints in the Rig tab, or rig without a head.",
            body.name
        ));
    }
    let hook = (body.nodes.iter())
        .position(|node| node.name.eq_ignore_ascii_case(HEAD_HOOK))
        .ok_or(format!("{} has no {HEAD_HOOK}", body.name))?;
    if weighted_names(body)
        .iter()
        .any(|name| name.eq_ignore_ascii_case(HEAD))
    {
        return Err(format!(
            "{} has its head in its own meshes, so the game hangs no head on it. Rig on it \
             without a head.",
            body.name
        ));
    }
    let joined = joined(body, head, hook);
    let (rig, mut said) = rigged(project, &joined, weigher, work)?;
    said.body = format!("{} with the head {}", body.name, head.name);
    let head_bones: Vec<String> = weighted_names(head);
    // The model's triangles, as the rig's meshes have them.
    let triangles: Vec<Vec<[u32; 3]>> =
        (crate::import(&project.source_path())?.model.meshes.iter())
            .map(|mesh| mesh.indices.as_chunks::<3>().0.to_vec())
            .collect();
    let (body_rig, head_rig, counts) = cut_at_neck(
        &rig,
        (body, head),
        (&head_bones, &triangles),
        (hook, part == HeadPart::Keep),
    )?;
    said.neck = Some((counts.0, counts.1, part));
    let body_files = crate::fbx::project_files_with(project, Some(&body_rig))?;
    let head_files = match part {
        HeadPart::Keep => None,
        HeadPart::New => {
            let mut named = project.clone();
            named.name = head_name.to_string();
            Some(crate::fbx::project_files_with(&named, Some(&head_rig))?)
        }
    };
    Ok((body_files, head_files, said))
}

/// The names of the nodes `model`'s skin has weight on.
fn weighted_names(model: &ModelIr) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for skin in model.meshes.iter().filter_map(|mesh| mesh.skin.as_ref()) {
        for (joints, weights) in skin.vertex_joints.iter().zip(&skin.vertex_weights) {
            for slot in 0..4 {
                if weights[slot] <= 0.0 {
                    continue;
                }
                let Some(node) = skin.joints.get(usize::from(joints[slot])) else {
                    continue;
                };
                let name = &model.nodes[*node].name;
                if !names.iter().any(|known| known.eq_ignore_ascii_case(name)) {
                    names.push(name.clone());
                }
            }
        }
    }
    names
}

/// `body` with `head` hung at its node `hook`, as one model: the head's
/// nodes that the body has not, under the body's nodes of the same names
/// or under `hook`, and the head's meshes in the body's space, bound to the
/// joined nodes. The rig takes it as a body whose head is its own.
fn joined(body: &ModelIr, head: &ModelIr, hook: usize) -> ModelIr {
    let mut joined = body.clone();
    let hook_world = mat(&body.nodes[hook].world);
    let named = |nodes: &[asset_odyssey::model::NodeIr], name: &str| {
        nodes
            .iter()
            .position(|node| node.name.eq_ignore_ascii_case(name))
    };
    // Each head node's node in the joined model.
    let mut at: Vec<usize> = Vec::with_capacity(head.nodes.len());
    for (index, node) in head.nodes.iter().enumerate() {
        if index == 0 {
            at.push(hook);
            continue;
        }
        if let Some(found) = named(&joined.nodes, &node.name) {
            at.push(found);
            continue;
        }
        let parent = node
            .parent
            .and_then(|parent| at.get(parent).copied())
            .unwrap_or(hook);
        let world = hook_world * mat(&node.world);
        let (_, turn, place) =
            (mat(&joined.nodes[parent].world).inverse() * world).to_scale_rotation_translation();
        let columns = world.to_cols_array_2d();
        let mut rows = [[0.0; 4]; 4];
        for (column, values) in columns.iter().enumerate() {
            for (row, value) in values.iter().enumerate() {
                rows[row][column] = *value;
            }
        }
        joined.nodes.push(asset_odyssey::model::NodeIr {
            name: node.name.clone(),
            parent: Some(parent),
            translation: place.to_array(),
            rotation: turn.normalize().to_array(),
            world: rows,
            animated: node.animated,
        });
        at.push(joined.nodes.len() - 1);
    }
    for mesh in &head.meshes {
        let place = hook_world * mat(&head.nodes[mesh.node].world);
        let mut mesh = mesh.clone();
        for point in &mut mesh.positions {
            *point = place.transform_point3(Vec3::from_array(*point)).to_array();
        }
        for normal in &mut mesh.normals {
            *normal = place
                .transform_vector3(Vec3::from_array(*normal))
                .normalize_or(Vec3::Z)
                .to_array();
        }
        mesh.node = 0;
        if let Some(skin) = &mut mesh.skin {
            skin.joints = skin
                .joints
                .iter()
                .map(|&joint| at.get(joint).copied().unwrap_or(hook))
                .collect();
        }
        joined.meshes.push(mesh);
    }
    joined
}

/// `rig`, made on a body joined with its head (`joined`), cut at the neck:
/// the body part on the body's own skeleton, the head part on the head's,
/// in the head's space, and how many triangles each has. A triangle is the
/// head's when it lies above the plane of the KOTOR head's neck ring
/// (`neck_plane`) and most of its corners follow a bone named in
/// `head_bones` more than any other. A triangle that crosses the plane is
/// cut in two along it, with new vertices whose places, normals, weights
/// and texture places are blended (`RigMesh::added`). A weight on a node the part's
/// skeleton has not goes to its nearest node above that the part has.
fn cut_at_neck(
    rig: &crate::fbx::Rig,
    (body, head): (&ModelIr, &ModelIr),
    (head_bones, triangles): (&[String], &[Vec<[u32; 3]>]),
    (hook, fit_neck): (usize, bool),
) -> Result<(crate::fbx::Rig, crate::fbx::Rig, (usize, usize)), String> {
    use crate::fbx::{Rig, RigMesh};
    let in_head = |name: &str| {
        head_bones
            .iter()
            .any(|known| known.eq_ignore_ascii_case(name))
    };
    // Each rig node's index in the body and in the head, by name, or the
    // nearest node above it that the part has.
    let to_part = |part: &ModelIr| -> Vec<Option<usize>> {
        (0..rig.nodes.len())
            .map(|index| {
                let mut at = Some(index);
                while let Some(node) = at {
                    let name = &rig.nodes[node].0;
                    if let Some(found) =
                        (part.nodes.iter()).position(|known| known.name.eq_ignore_ascii_case(name))
                    {
                        return Some(found);
                    }
                    at = rig.nodes[node].1;
                }
                None
            })
            .collect()
    };
    let (body_of, head_of) = (to_part(body), to_part(head));
    // The parts' skeletons, as the rig writes one: every node of the part
    // but its own root and the nodes that only held its own meshes, each
    // with its parent among them; and each part node's place in it.
    let skeleton = |part: &ModelIr| -> (Vec<crate::fbx::RigNode>, Vec<Option<usize>>) {
        let mesh_nodes: BTreeSet<usize> = part.meshes.iter().map(|mesh| mesh.node).collect();
        let has_children = |index: usize| part.nodes.iter().any(|node| node.parent == Some(index));
        let kept: Vec<usize> = (1..part.nodes.len())
            .filter(|&index| !mesh_nodes.contains(&index) || has_children(index))
            .collect();
        let mut number = vec![None; part.nodes.len()];
        for (at, &index) in kept.iter().enumerate() {
            number[index] = Some(at);
        }
        let nodes = (kept.iter())
            .map(|&index| {
                let node = &part.nodes[index];
                let parent = node.parent.and_then(|parent| number[parent]);
                (node.name.clone(), parent, node.translation, node.rotation)
            })
            .collect();
        (nodes, number)
    };
    let (body_nodes, body_number) = skeleton(body);
    let (head_nodes, head_number) = skeleton(head);
    let hook_world = mat(&body.nodes[hook].world);
    let hook_back = hook_world.inverse();
    // The plane of the KOTOR head's neck ring, as the head hangs on the
    // body: the model is cut along it, where the game's body meets its
    // head.
    let (centre, up, ring) = neck_plane(head, hook_world);
    // The ring's widest reach from its middle, along the plane.
    let ring_reach = (ring.iter())
        .map(|at| {
            let off = *at - centre;
            (off - up * up.dot(off)).length()
        })
        .fold(0.0_f32, f32::max);
    let mut body_meshes = Vec::new();
    let mut head_meshes = Vec::new();
    let (mut body_count, mut head_count) = (0, 0);
    for (number, mesh) in rig.meshes.iter().enumerate() {
        // Each vertex's weights, by the rig's nodes.
        let mut weights: Vec<Vec<(usize, f32)>> = vec![Vec::new(); mesh.positions.len()];
        for (bone, moved) in &mesh.skin {
            for &(vertex, weight) in moved {
                if let Some(found) = weights.get_mut(vertex as usize) {
                    found.push((*bone, weight));
                }
            }
        }
        let mut positions: Vec<Vec3> = mesh
            .positions
            .iter()
            .map(|point| Vec3::from_array(*point))
            .collect();
        let mut normals: Vec<Vec3> = mesh
            .normals
            .iter()
            .map(|normal| Vec3::from_array(*normal))
            .collect();
        let source = positions.len() as u32;
        // The vertices made where an edge crosses the plane: each between
        // two vertices of the mesh, that share of the way.
        let mut added: Vec<(u32, u32, f32)> = Vec::new();
        let mut crossing: std::collections::HashMap<(u32, u32), u32> =
            std::collections::HashMap::new();
        let side = |point: Vec3| up.dot(point - centre);
        let head_bone = |found: &[(usize, f32)]| {
            (found.iter())
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .and_then(|(bone, _)| rig.nodes.get(*bone))
                .is_some_and(|node| in_head(&node.0))
        };
        let triangles = triangles.get(number).cloned().unwrap_or_else(Vec::new);
        let (mut to_body, mut to_head) = (Vec::new(), Vec::new());
        for corners in triangles {
            if corners.iter().any(|&corner| corner >= source) {
                continue;
            }
            let sides = corners.map(|corner| side(positions[corner as usize]));
            let above = sides.iter().filter(|&&s| s >= 0.0).count();
            // A triangle wholly on one side, or cut into a part above the
            // plane and a part below it. The new vertex on an edge is
            // shared by the triangles on both sides of that edge.
            let (upper, lower): (Vec<u32>, Vec<u32>) = if above == 3 || above == 0 {
                match above {
                    3 => (corners.to_vec(), Vec::new()),
                    _ => (Vec::new(), corners.to_vec()),
                }
            } else {
                let mut upper = Vec::new();
                let mut lower = Vec::new();
                for at in 0..3 {
                    let (a, b) = (corners[at], corners[(at + 1) % 3]);
                    let (sa, sb) = (sides[at], sides[(at + 1) % 3]);
                    if sa >= 0.0 {
                        upper.push(a);
                    } else {
                        lower.push(a);
                    }
                    if (sa >= 0.0) != (sb >= 0.0) {
                        let key = (a.min(b), a.max(b));
                        let made = match crossing.get(&key) {
                            Some(&made) => made,
                            None => {
                                let (from, to) = key;
                                let (sf, st) =
                                    (side(positions[from as usize]), side(positions[to as usize]));
                                let share = (sf / (sf - st)).clamp(0.0, 1.0);
                                let point =
                                    positions[from as usize].lerp(positions[to as usize], share);
                                let normal = normals
                                    .get(from as usize)
                                    .copied()
                                    .unwrap_or(Vec3::Z)
                                    .lerp(
                                        normals.get(to as usize).copied().unwrap_or(Vec3::Z),
                                        share,
                                    )
                                    .normalize_or(Vec3::Z);
                                let mut blended: Vec<(usize, f32)> = Vec::new();
                                for (weights_of, part) in [(from, 1.0 - share), (to, share)] {
                                    for &(bone, weight) in &weights[weights_of as usize] {
                                        match blended.iter_mut().find(|(known, _)| *known == bone) {
                                            Some(found) => found.1 += weight * part,
                                            None => blended.push((bone, weight * part)),
                                        }
                                    }
                                }
                                positions.push(point);
                                normals.push(normal);
                                weights.push(normalized(blended));
                                added.push((from, to, share));
                                let made = (positions.len() - 1) as u32;
                                crossing.insert(key, made);
                                made
                            }
                        };
                        upper.push(made);
                        lower.push(made);
                    }
                }
                (upper, lower)
            };
            // The part above the plane is the head's where most of the
            // corners it has of the triangle follow the head's bones, else
            // the body's, as a shoulder pad that rises above the neck line.
            let own: Vec<u32> = upper
                .iter()
                .copied()
                .filter(|&corner| corner < source)
                .collect();
            let heads = own
                .iter()
                .filter(|&&corner| head_bone(&weights[corner as usize]))
                .count();
            // Where the game's head stays, a piece above the neck line that
            // stands close around the neck goes with the head too: a sliver
            // of the model's collar would stick up through the game's neck.
            let near_neck = fit_neck
                && !own.is_empty()
                && own.iter().all(|&corner| {
                    let off = positions[corner as usize] - centre;
                    (off - up * up.dot(off)).length() < ring_reach * NECK_NEAR
                });
            let upper_is_head =
                (!own.is_empty() && heads * 2 >= own.len().max(1) && heads > 0) || near_neck;
            let fan = |polygon: &[u32], into: &mut Vec<[u32; 3]>| {
                for at in 1..polygon.len().saturating_sub(1) {
                    into.push([polygon[0], polygon[at], polygon[at + 1]]);
                }
            };
            if upper_is_head {
                fan(&upper, &mut to_head);
            } else {
                fan(&upper, &mut to_body);
            }
            fan(&lower, &mut to_body);
        }
        body_count += to_body.len();
        head_count += to_head.len();
        // Where the game's head stays on the new body, the body's neck
        // closes in on the head's neck ring, so no gap or edge stands out
        // around it (`fit_to_ring`).
        if fit_neck {
            let used: std::collections::BTreeSet<u32> = to_body.iter().flatten().copied().collect();
            for &vertex in &used {
                let at = vertex as usize;
                let neckness: f32 = (weights[at].iter())
                    .filter(|(bone, _)| rig.nodes.get(*bone).is_some_and(|node| in_head(&node.0)))
                    .map(|(_, weight)| weight)
                    .sum();
                positions[at] = fit_to_ring(positions[at], (centre, up, &ring), neckness);
            }
        }
        // The weights again as the rig keeps them: each node with the
        // vertices it moves.
        let mut skin: Vec<(usize, Vec<(u32, f32)>)> = Vec::new();
        for (vertex, found) in weights.iter().enumerate() {
            for &(bone, weight) in found {
                match skin.iter_mut().find(|(known, _)| *known == bone) {
                    Some((_, moved)) => moved.push((vertex as u32, weight)),
                    None => skin.push((bone, vec![(vertex as u32, weight)])),
                }
            }
        }
        let positions: Vec<[f32; 3]> = positions.iter().map(|point| point.to_array()).collect();
        let normals: Vec<[f32; 3]> = normals.iter().map(|normal| normal.to_array()).collect();
        let remapped = |map: &[Option<usize>], number: &[Option<usize>]| {
            let mut remade: Vec<(usize, Vec<(u32, f32)>)> = Vec::new();
            for (bone, moved) in &skin {
                let Some(Some(part_node)) = map.get(*bone) else {
                    continue;
                };
                let Some(Some(at)) = number.get(*part_node) else {
                    continue;
                };
                let at = *at;
                match remade.iter_mut().find(|(known, _)| *known == at) {
                    Some((_, known)) => known.extend(moved.iter().copied()),
                    None => remade.push((at, moved.clone())),
                }
            }
            // Weights of one vertex on one node, added up.
            for (_, moved) in &mut remade {
                moved.sort_by_key(|(vertex, _)| *vertex);
                moved.dedup_by(|b, a| {
                    if a.0 == b.0 {
                        a.1 += b.1;
                        true
                    } else {
                        false
                    }
                });
            }
            remade
        };
        body_meshes.push(RigMesh {
            positions: positions.clone(),
            normals: normals.clone(),
            skin: remapped(&body_of, &body_number),
            triangles: Some(to_body),
            added: added.clone(),
        });
        head_meshes.push(RigMesh {
            positions: (positions.iter())
                .map(|point| {
                    hook_back
                        .transform_point3(Vec3::from_array(*point))
                        .to_array()
                })
                .collect(),
            normals: (normals.iter())
                .map(|normal| {
                    hook_back
                        .transform_vector3(Vec3::from_array(*normal))
                        .normalize_or(Vec3::Z)
                        .to_array()
                })
                .collect(),
            skin: remapped(&head_of, &head_number),
            triangles: Some(to_head),
            added,
        });
    }
    if head_count == 0 {
        return Err(
            "No part of the model follows the head's bones, so no head was cut off. \
                    Is the model turned to face +Y?"
                .into(),
        );
    }
    let body_rig = Rig {
        nodes: body_nodes,
        supermodel: body.supermodel.clone(),
        animation_root: crate::fbx::animation_root_name(body),
        meshes: body_meshes,
    };
    let head_rig = Rig {
        nodes: head_nodes,
        supermodel: head.supermodel.clone(),
        animation_root: crate::fbx::animation_root_name(head),
        meshes: head_meshes,
    };
    Ok((body_rig, head_rig, (body_count, head_count)))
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

/// A head part's `files` (`rigged_with_head`) kept as the model project
/// `name` in `root`: a new project made from them, or, where a project of
/// that name is there already, its new source, the old one kept in its
/// history. Each file is written into `folder` first. What to say.
pub fn take_head(
    root: &Path,
    name: &str,
    files: &[(String, Vec<u8>)],
    folder: &Path,
) -> Result<String, String> {
    std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let mut written = Vec::new();
    for (file, bytes) in files {
        let path = folder.join(file);
        std::fs::write(&path, bytes).map_err(|error| format!("{}: {error}", path.display()))?;
        written.push(path);
    }
    let (fbx, textures) = written.split_first().ok_or("the rig wrote no head file")?;
    let imported = crate::import(fbx)?;
    if !crate::export::is_body(&imported.model) {
        return Err(format!(
            "{}: the rigged head read back has no skin",
            fbx.display()
        ));
    }
    match ModelProject::open(&root.join(name)) {
        Ok(mut project) => {
            let history = project.take_new_source(fbx, textures, imported.hooks.clone())?;
            Ok(format!(
                "The head is the new source of the model project {name}. Its old source is kept \
                 in {history}."
            ))
        }
        Err(_) => {
            let mut project = ModelProject::create(root, name, fbx, textures)?;
            project.hooks = imported.hooks.clone();
            project.save()?;
            Ok(format!("The head is the new model project {name}."))
        }
    }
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

    /// The places a rig keeps (`kept_places`). Each joint stands where the
    /// fits put it, turned as the rest skeleton turns it, with no scale. A fit
    /// that lengthens the forearm by half moves the hand 0.5 m further out,
    /// and the turn of the hand stays the rest's.
    #[test]
    fn kept_places_move_joints_and_keep_their_turns() {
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
            node("forearm", Some(0)),
            node("hand", Some(1)),
        ];
        let turned = Quat::from_rotation_x(0.3);
        let rest = vec![
            Mat4::IDENTITY,
            Mat4::from_translation(Vec3::new(1.0, 0.0, 0.0)),
            Mat4::from_rotation_translation(turned, Vec3::new(2.0, 0.0, 0.0)),
        ];
        let fits = vec![crate::project::JointFit {
            scale: 1.5,
            turn: Quat::from_rotation_z(0.2).to_array(),
            ..crate::project::JointFit::new("forearm")
        }];
        let kept = kept_places(&nodes, &rest, &fits);
        let fitted = fitted_worlds(&nodes, &rest, &fits);
        let (scale, turn, place) = kept[2].to_scale_rotation_translation();
        assert!((scale - Vec3::ONE).length() < 1e-5, "{scale}");
        assert!(turn.angle_between(turned) < 1e-5);
        assert!(place.distance(fitted[2].w_axis.truncate()) < 1e-5);
        assert!((place.distance(Vec3::new(1.0, 0.0, 0.0)) - 1.5).abs() < 1e-5);
    }
}
