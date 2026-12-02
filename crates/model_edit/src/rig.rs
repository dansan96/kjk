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
    /// For a model whose neck is open already (`open_neck`), as after an
    /// earlier rig with a separate head: the height of the game head's neck
    /// ring that the model's own neck was matched to (meters).
    pub matched_neck: Option<f32>,
}

impl Said {
    /// What the rig did, in sentences.
    pub fn text(&self) -> String {
        let kind = if self.head { "head" } else { "body" };
        let mut said = match self.matched_neck {
            Some(neck) => format!(
                "Rigged on {}. The model has no head of its own, as its neck is open, so its \
                 neck was matched to the game head's neck at {neck:.2} m. It was scaled by {:.3}.",
                self.body, self.scale
            ),
            None => format!(
                "Rigged on {}. The model was scaled by {:.3} to the {kind}'s height of {:.2} m.",
                self.body, self.scale, self.height
            ),
        };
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
    // The head's corners in the body's space, mesh by mesh.
    let parts: Vec<(Vec<Vec3>, Vec<[u32; 3]>)> = (head.meshes.iter())
        .map(|mesh| {
            let place = hook * mat(&head.nodes[mesh.node].world);
            let points = (mesh.positions.iter())
                .map(|point| place.transform_point3(Vec3::from_array(*point)))
                .collect();
            (points, mesh.indices.as_chunks::<3>().0.to_vec())
        })
        .collect();
    let lowest = (parts.iter())
        .flat_map(|(points, _)| points)
        .map(|point| point.z)
        .fold(f32::MAX, f32::min);
    let level = (Vec3::new(0.0, 0.0, lowest), Vec3::Z, Vec::new());
    let mean = |ring: &Vec<Vec3>| ring.iter().map(|point| point.z).sum::<f32>() / ring.len() as f32;
    let ring = open_rings(&parts)
        .into_iter()
        .min_by(|a, b| mean(a).total_cmp(&mean(b)));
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

/// How far below the cut the body is bent to meet the game head's neck
/// (meters, `conform_neck`).
const CONFORM_DEPTH: f32 = 0.15;
/// The farthest the body's edge at the cut is moved in toward the game
/// head's neck ring (meters, `conform_neck`). A wider gap, as a deep
/// V-neck leaves, is closed by the band (`bridge_neck`).
const MOST_CONFORM: f32 = 0.04;
/// How far from the neck's middle the collar's edge reaches, as a share of
/// the game head's neck ring's reach (`conform_neck`). A deep V-neck's edge
/// reaches about 1.6 times as far. An open edge farther out is no collar's.
const COLLAR_REACH: f32 = 1.8;
/// How many rounds the bend is spread over the body (`conform_neck`).
const CONFORM_ROUNDS: usize = 400;

/// The body's own surface bent so its edge at the cut meets the game
/// head's neck `ring` (about `centre`, `up` the way up), with no new
/// triangles. Each point of the edge, the open edge of `triangles` along
/// the cut within `COLLAR_REACH` of the neck, is moved in toward the
/// middle of the neck until it stands no
/// farther out than the ring that way, times `room`, by at most
/// `MOST_CONFORM`. The move is then spread smoothly over the body down to
/// `CONFORM_DEPTH` below the cut: each point there moves by the mean of its
/// neighbors' moves, round after round, and the points at that depth, and
/// those farther from the neck than 2.5 times the ring's `reach`, stay
/// where they are. Points at one place move as one. So the collar closes
/// in on the neck with its own texture, and its triangles keep their
/// shapes as well as a smooth bend allows.
fn conform_neck(
    positions: &mut [Vec3],
    triangles: &[[u32; 3]],
    (centre, up, ring): (Vec3, Vec3, &[Vec3]),
    (reach, room): (f32, f32),
) {
    if ring.len() < 3 || triangles.is_empty() {
        return;
    }
    let flat = |point: Vec3| {
        let off = point - centre;
        off - up * up.dot(off)
    };
    let height = |point: Vec3| up.dot(point - centre);
    // Points at one place, as one.
    let key = |point: Vec3| (point * 1000.0).round().as_ivec3().to_array();
    let mut group_of: std::collections::HashMap<[i32; 3], usize> = std::collections::HashMap::new();
    let mut groups: Vec<Vec<u32>> = Vec::new();
    let mut vertex_group: std::collections::HashMap<u32, usize> = std::collections::HashMap::new();
    for &vertex in triangles.iter().flatten() {
        if vertex_group.contains_key(&vertex) {
            continue;
        }
        let at = *group_of
            .entry(key(positions[vertex as usize]))
            .or_insert_with(|| {
                groups.push(Vec::new());
                groups.len() - 1
            });
        groups[at].push(vertex);
        vertex_group.insert(vertex, at);
    }
    let place = |group: usize| positions[groups[group][0] as usize];
    // Each group's neighbors, and the edges only one triangle uses.
    let mut neighbors: Vec<Vec<usize>> = vec![Vec::new(); groups.len()];
    let mut uses: std::collections::HashMap<(usize, usize), u32> = std::collections::HashMap::new();
    for corners in triangles {
        let [a, b, c] = corners.map(|vertex| vertex_group[&vertex]);
        for (from, to) in [(a, b), (b, c), (c, a)] {
            if from == to {
                continue;
            }
            neighbors[from].push(to);
            *uses.entry((from.min(to), from.max(to))).or_default() += 1;
        }
    }
    for found in &mut neighbors {
        found.sort_unstable();
        found.dedup();
    }
    // Only the collar's edge around the neck is bent in. An open edge
    // farther out at the cut's height, as a shoulder pad's, stays where it
    // is.
    let near_cut = |group: usize| {
        let point = place(group);
        height(point).abs() < 0.01 && flat(point).length() < reach * COLLAR_REACH
    };
    // The moves of the edge's points at the cut.
    let mut moves: Vec<Vec3> = vec![Vec3::ZERO; groups.len()];
    let mut fixed: Vec<bool> = vec![false; groups.len()];
    for (&(a, b), &count) in &uses {
        if count != 1 || !near_cut(a) || !near_cut(b) {
            continue;
        }
        for group in [a, b] {
            if fixed[group] {
                continue;
            }
            fixed[group] = true;
            let out = flat(place(group));
            let Some(way) = out.try_normalize() else {
                continue;
            };
            // The ring's reach the way the point lies.
            let limit = (ring.iter())
                .map(|at| flat(*at))
                .filter_map(|at| Some((at.try_normalize()?.dot(way), at.length())))
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .map_or(0.0, |(_, length)| length * room);
            let over = out.length() - limit;
            if over > 0.0 {
                moves[group] = -way * over.min(MOST_CONFORM);
            }
        }
    }
    if !fixed.iter().any(|&known| known) {
        return;
    }
    // The points that stay: below the bend, or far from the neck.
    for (group, stays) in fixed.iter_mut().enumerate() {
        let point = place(group);
        if height(point) < -CONFORM_DEPTH || flat(point).length() > reach * 2.5 {
            *stays = true;
        }
    }
    // The bend, spread round after round.
    for _ in 0..CONFORM_ROUNDS {
        let mut next = moves.clone();
        for group in 0..groups.len() {
            if fixed[group] || neighbors[group].is_empty() {
                continue;
            }
            let sum: Vec3 = neighbors[group].iter().map(|&other| moves[other]).sum();
            next[group] = sum / neighbors[group].len() as f32;
        }
        moves = next;
    }
    for (group, vertices) in groups.iter().enumerate() {
        for &vertex in vertices {
            positions[vertex as usize] += moves[group];
        }
    }
}

/// How far from the neck line's middle, as a share of the game head's neck
/// ring's reach, a piece of the model above the line still goes with the
/// head where the game's head stays.
const NECK_NEAR: f32 = 1.6;
/// How far outside the game head's neck ring the body's neck closes in to,
/// as a share of the ring's radius, so it does not poke through the head.
const NECK_ROOM: f32 = 1.03;

/// The height of a model's own open neck, where a model whose head was
/// taken off (by an earlier rig with a separate head, or by its maker)
/// ends: the highest ring of open edges in the top fifth of the model,
/// about its middle, no wider than a neck, with nothing of the model above
/// it near its middle. None for a model with a head of its own. `meshes`
/// are each mesh's points (and normals), `triangles` each mesh's
/// triangles, and `low` and `high` the corners of the model's box.
fn open_neck(
    meshes: &[(Vec<Vec3>, Vec<Vec3>)],
    triangles: &[Vec<[u32; 3]>],
    (low, high): (Vec3, Vec3),
) -> Option<f32> {
    let parts: Vec<(Vec<Vec3>, Vec<[u32; 3]>)> = (meshes.iter().zip(triangles))
        .map(|((points, _), triangles)| (points.clone(), triangles.clone()))
        .collect();
    let tall = high.z - low.z;
    let middle = glam::Vec2::new((low.x + high.x) / 2.0, (low.y + high.y) / 2.0);
    let mut best: Option<f32> = None;
    for ring in open_rings(&parts) {
        if ring.len() < 6 {
            continue;
        }
        let centre = ring.iter().copied().sum::<Vec3>() / ring.len() as f32;
        if centre.z < low.z + NECK_TOP_SHARE * tall
            || (centre.truncate() - middle).length() > 0.1 * tall
        {
            continue;
        }
        let reach = (ring.iter())
            .map(|point| (point.truncate() - centre.truncate()).length())
            .fold(0.0_f32, f32::max);
        if reach > 0.12 * tall || reach < 0.01 * tall {
            continue;
        }
        let top = ring.iter().map(|point| point.z).fold(f32::MIN, f32::max);
        let covered = (meshes.iter()).flat_map(|(points, _)| points).any(|point| {
            point.z > top + 0.03 * tall
                && (point.truncate() - centre.truncate()).length() < reach * 1.5
        });
        if !covered && best.is_none_or(|known| centre.z > known) {
            best = Some(centre.z);
        }
    }
    best
}

/// A model's open neck lies in this top share of its height.
const NECK_TOP_SHARE: f32 = 0.8;

/// The rings of open edges of `parts` (each mesh's points and triangles):
/// edges that only one triangle uses, joined where they touch, each ring as
/// its points. Points at one place (within a millimeter) count as one, so
/// a seam of the texture is no open edge.
fn open_rings(parts: &[(Vec<Vec3>, Vec<[u32; 3]>)]) -> Vec<Vec<Vec3>> {
    let key = |point: Vec3| (point * 1000.0).round().as_ivec3().to_array();
    let mut place_of: std::collections::HashMap<[i32; 3], Vec3> = std::collections::HashMap::new();
    let mut edges: std::collections::HashMap<([i32; 3], [i32; 3]), u32> =
        std::collections::HashMap::new();
    for (points, triangles) in parts {
        for point in points {
            place_of.insert(key(*point), *point);
        }
        for corners in triangles {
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
    let mut ring_of: std::collections::HashMap<[i32; 3], usize> = std::collections::HashMap::new();
    let mut rings: Vec<Vec<[i32; 3]>> = Vec::new();
    for (&(a, b), _) in edges.iter().filter(|(_, used)| **used == 1) {
        match (ring_of.get(&a).copied(), ring_of.get(&b).copied()) {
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
    (rings.into_iter())
        .filter(|ring| ring.len() >= 3)
        .map(|ring| {
            ring.iter()
                .filter_map(|point| place_of.get(point).copied())
                .collect()
        })
        .collect()
}

/// Two texture places farther apart than this (a share of the texture's
/// width) lie on different pieces of a texture (`bridge_neck`).
const TEXTURE_JUMP: f32 = 0.05;

/// A mesh's texture places (`uv1` of the source mesh) and its color
/// texture (width, height and RGBA texels, rows from the top), for the
/// texture of the band at the neck (`bridge_neck`).
type BandColors<'a> = (&'a [[f32; 2]], (u32, u32, &'a [u8]));

/// The texture place of the vertex `at` of `mesh`: the source mesh's
/// (`uv1`) for one of its own, blended between two of them for one a cut
/// made (`RigMesh::added`). None where it cannot be found.
fn texture_place(mesh: &RigMesh, uv1: &[[f32; 2]], at: u32) -> Option<[f32; 2]> {
    let own = uv1.len() as u32;
    if at < own {
        return uv1.get(at as usize).copied();
    }
    let &(from, to, share) = mesh.added.get((at - own) as usize)?;
    if from >= at || to >= at {
        return None;
    }
    let (a, b) = (
        texture_place(mesh, uv1, from)?,
        texture_place(mesh, uv1, to)?,
    );
    Some([a[0] + (b[0] - a[0]) * share, a[1] + (b[1] - a[1]) * share])
}

/// How wide each row of the band at the neck is at most (meters,
/// `bridge_neck`), about the length of a collar's triangle edges, so the
/// band's triangles are about as large as the collar's.
const ROW_STEP: f32 = 0.012;
/// The most rows the band at the neck is split into.
const MOST_ROWS: usize = 6;

/// Two points of the cut edge within this angle of each other about the
/// neck (degrees) are on one line out from it (`bridge_neck`).
const RIM_ANGLE: f32 = 4.0;
/// A point of the cut edge this much nearer to the neck than another on
/// its line out (meters) is on the inner face of a collar (`bridge_neck`).
const RIM_DEPTH: f32 = 0.003;

/// An edge by the places of its two ends, to the millimeter.
type EdgeKey = ([i32; 3], [i32; 3]);

/// The open edges of `mesh` along a cut at the neck plane (`centre`, `up`):
/// each edge only one triangle uses, both of its ends within 1 cm of the
/// plane and nearer to the neck's middle than the ring's `reach` times
/// `COLLAR_REACH`.
/// Points at one place count as one. Each edge as its two vertices.
fn cut_edge(mesh: &RigMesh, (centre, up): (Vec3, Vec3), reach: f32) -> Vec<(u32, u32)> {
    let key = |at: u32| {
        let point = Vec3::from_array(mesh.positions[at as usize]);
        (point * 1000.0).round().as_ivec3().to_array()
    };
    let near = |at: u32| {
        let off = Vec3::from_array(mesh.positions[at as usize]) - centre;
        up.dot(off).abs() < 0.01 && (off - up * up.dot(off)).length() < reach * COLLAR_REACH
    };
    let Some(triangles) = &mesh.triangles else {
        return Vec::new();
    };
    // Each edge by its two ends' places: one of its vertex pairs, and how
    // many triangles use it.
    let mut used: std::collections::HashMap<EdgeKey, (u32, u32, u32)> =
        std::collections::HashMap::new();
    for corners in triangles {
        if corners
            .iter()
            .any(|&at| at as usize >= mesh.positions.len())
        {
            continue;
        }
        for (a, b) in [
            (corners[0], corners[1]),
            (corners[1], corners[2]),
            (corners[2], corners[0]),
        ] {
            let (ka, kb) = (key(a), key(b));
            if ka == kb {
                continue;
            }
            used.entry((ka.min(kb), ka.max(kb))).or_insert((a, b, 0)).2 += 1;
        }
    }
    (used.values())
        .filter(|(a, b, count)| *count == 1 && near(*a) && near(*b))
        .map(|(a, b, _)| (*a, *b))
        .collect()
}

/// A band in `mesh` that joins its edge at the cut (`cut_edge`) to the game
/// head's neck `ring` (its points, about `centre`, `up` the way up): a
/// point on the ring for each of the ring's points, following the `neck`
/// node alone, as the game's head does. The band is split into rows across
/// its width (`ROW_STEP`). Each row has a point for each of the edge's
/// points, and the last row is joined to the ring with triangles matched by
/// their angle about the neck. The band's triangles face outward and up.
/// How many triangles it made.
fn bridge_neck(
    mesh: &mut RigMesh,
    (centre, up, ring): (Vec3, Vec3, &[Vec3]),
    (reach, neck): (f32, usize),
    colors: Option<BandColors>,
) -> usize {
    let edge = cut_edge(mesh, (centre, up), reach);
    if edge.len() < 3 || ring.len() < 3 {
        return 0;
    }
    // Angles about the neck, in the plane.
    let across = up.any_orthonormal_vector();
    let along = up.cross(across);
    let angle = |point: Vec3| {
        let off = point - centre;
        off.dot(along).atan2(off.dot(across))
    };
    // The edge's points, once each, by angle.
    let mut seen: std::collections::HashSet<[i32; 3]> = std::collections::HashSet::new();
    let mut outer: Vec<(f32, u32)> = Vec::new();
    for &(a, b) in &edge {
        for at in [a, b] {
            let point = Vec3::from_array(mesh.positions[at as usize]);
            if seen.insert((point * 1000.0).round().as_ivec3().to_array()) {
                outer.push((angle(point), at));
            }
        }
    }
    // Where the cut runs through a collar of some thickness, its edge has
    // points on both faces, the outer one and the one inside. The band
    // joins the outer face alone, so the collar's rim does not stand out
    // past it as a ledge: a point is left out where another point of the
    // edge, at nearly the same angle about the neck, stands farther out.
    let distance = |at: u32| {
        let off = Vec3::from_array(mesh.positions[at as usize]) - centre;
        (off - up * up.dot(off)).length()
    };
    let near_angle = |a: f32, b: f32| {
        let d = (a - b).rem_euclid(std::f32::consts::TAU);
        d.min(std::f32::consts::TAU - d) < RIM_ANGLE.to_radians()
    };
    let inside: Vec<bool> = (outer.iter())
        .map(|&(at_angle, at)| {
            (outer.iter()).any(|&(other_angle, other)| {
                near_angle(at_angle, other_angle) && distance(other) > distance(at) + RIM_DEPTH
            })
        })
        .collect();
    let mut kept = inside.iter().map(|inside| !inside);
    outer.retain(|_| kept.next().unwrap_or(true));
    outer.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut inner: Vec<(f32, Vec3)> = ring.iter().map(|point| (angle(*point), *point)).collect();
    inner.sort_by(|a, b| a.0.total_cmp(&b.0));
    inner.dedup_by(|b, a| a.1.distance(b.1) < 1e-4);
    if outer.len() < 3 || inner.len() < 3 {
        return 0;
    }
    // The ring's points, added to the mesh.
    let nearest = |angle: f32| {
        (outer.iter())
            .min_by(|a, b| {
                let off = |at: f32| {
                    let d = (at - angle).rem_euclid(std::f32::consts::TAU);
                    d.min(std::f32::consts::TAU - d)
                };
                off(a.0).total_cmp(&off(b.0))
            })
            .map_or(0, |(_, at)| *at)
    };
    let first = mesh.positions.len() as u32;
    let mut follows: Vec<(u32, f32)> = Vec::new();
    for (index, (at, point)) in inner.iter().enumerate() {
        let source = nearest(*at);
        mesh.positions.push(point.to_array());
        mesh.normals.push(up.to_array());
        mesh.added.push((source, source, 0.0));
        follows.push((first + index as u32, 1.0));
    }
    match mesh.skin.iter_mut().find(|(bone, _)| *bone == neck) {
        Some((_, moved)) => moved.extend(follows),
        None => mesh.skin.push((neck, follows)),
    }
    // The ring's point at an angle about the neck, between its two points
    // on either side of that angle.
    let tau = std::f32::consts::TAU;
    let ring_at = |angle: f32| {
        let m = inner.len();
        let after = (0..m).find(|&k| inner[k].0 >= angle).unwrap_or(0);
        let before = (after + m - 1) % m;
        let (a, b) = (inner[before], inner[after]);
        let span = (b.0 - a.0).rem_euclid(tau).max(1e-6);
        let share = ((angle - a.0).rem_euclid(tau) / span).clamp(0.0, 1.0);
        a.1.lerp(b.1, share)
    };
    // The band is split into rows across its width, each row with a point
    // for each of the edge's points, so its triangles are about as large as
    // the collar's (`ROW_STEP`). A point of a row lies on the line from its
    // edge point to the ring, at that row's share of the way. Its weights
    // are the edge point's, and the neck's more and more toward the ring.
    let width = (outer.iter())
        .map(|&(at, vertex)| {
            Vec3::from_array(mesh.positions[vertex as usize]).distance(ring_at(at))
        })
        .sum::<f32>()
        / outer.len() as f32;
    let rows = ((width / ROW_STEP).ceil() as usize).clamp(1, MOST_ROWS);
    let mut weights_of_edge: std::collections::HashMap<u32, Vec<(usize, f32)>> =
        std::collections::HashMap::new();
    for (bone, moved) in &mesh.skin {
        for &(vertex, weight) in moved {
            weights_of_edge
                .entry(vertex)
                .or_default()
                .push((*bone, weight));
        }
    }
    // Each band point's edge point, whose texture it continues.
    let mut column: std::collections::HashMap<u32, u32> = (outer.iter())
        .map(|&(_, vertex)| (vertex, vertex))
        .collect();
    let mut row_points: Vec<Vec<u32>> = vec![outer.iter().map(|&(_, vertex)| vertex).collect()];
    let mut row_weights: std::collections::BTreeMap<usize, Vec<(u32, f32)>> =
        std::collections::BTreeMap::new();
    for row in 1..rows {
        let share = row as f32 / rows as f32;
        let mut points = Vec::with_capacity(outer.len());
        for &(at, vertex) in &outer {
            let from = Vec3::from_array(mesh.positions[vertex as usize]);
            let fresh = mesh.positions.len() as u32;
            mesh.positions
                .push(from.lerp(ring_at(at), share).to_array());
            mesh.normals.push(up.to_array());
            mesh.added.push((vertex, vertex, 0.0));
            let mut blended: Vec<(usize, f32)> =
                (weights_of_edge.get(&vertex)).map_or_else(Vec::new, |found| {
                    found
                        .iter()
                        .map(|&(bone, weight)| (bone, weight * (1.0 - share)))
                        .collect()
                });
            match blended.iter_mut().find(|(bone, _)| *bone == neck) {
                Some((_, weight)) => *weight += share,
                None => blended.push((neck, share)),
            }
            for (bone, weight) in normalized(blended) {
                row_weights.entry(bone).or_default().push((fresh, weight));
            }
            column.insert(fresh, vertex);
            points.push(fresh);
        }
        row_points.push(points);
    }
    for (bone, vertices) in row_weights {
        match mesh.skin.iter_mut().find(|(known, _)| *known == bone) {
            Some((_, known)) => known.extend(vertices),
            None => mesh.skin.push((bone, vertices)),
        }
    }
    let mut made = Vec::new();
    let n = outer.len();
    for pair in row_points.windows(2) {
        let (above, below) = (&pair[0], &pair[1]);
        for i in 0..n {
            let (a, b) = (above[i], above[(i + 1) % n]);
            let (c, d) = (below[(i + 1) % n], below[i]);
            made.push([a, b, c]);
            made.push([a, c, d]);
        }
    }
    let last = row_points.last().cloned().unwrap_or_else(Vec::new);
    // The band, zipped between the two edges by angle: each edge's angles
    // unwrapped to run once around from the edge's first point, the ring's
    // starting at its point nearest that first point.
    let m = inner.len();
    let gap = |a: f32, b: f32| {
        let d = (a - b).rem_euclid(tau);
        d.min(tau - d)
    };
    let start = (0..m)
        .min_by(|&a, &b| gap(inner[a].0, outer[0].0).total_cmp(&gap(inner[b].0, outer[0].0)))
        .unwrap_or(0);
    let outer_at: Vec<f32> = (0..=n)
        .map(|i| if i < n { outer[i].0 } else { outer[0].0 + tau })
        .collect();
    let mut inner_at: Vec<f32> = Vec::with_capacity(m + 1);
    for j in 0..m {
        let mut at = inner[(start + j) % m].0;
        if let Some(&before) = inner_at.last() {
            while at < before {
                at += tau;
            }
        }
        inner_at.push(at);
    }
    // The ring's run starts within half a turn of the edge's first point.
    let shift = inner_at[0] - outer_at[0];
    let shift = if shift > std::f32::consts::PI {
        -tau
    } else if shift < -std::f32::consts::PI {
        tau
    } else {
        0.0
    };
    for at in &mut inner_at {
        *at += shift;
    }
    inner_at.push(inner_at[0] + tau);
    let ring_point = |j: usize| first + ((start + j) % m) as u32;
    let (mut i, mut j) = (0usize, 0usize);
    while i < n || j < m {
        if i < n && (j >= m || outer_at[i + 1] <= inner_at[j + 1]) {
            made.push([last[i], last[(i + 1) % n], ring_point(j)]);
            i += 1;
        } else {
            made.push([last[i % n], ring_point(j + 1), ring_point(j)]);
            j += 1;
        }
    }
    // Each triangle turned to face outward and up.
    let point = |at: u32| Vec3::from_array(mesh.positions[at as usize]);
    for triangle in &mut made {
        let [a, b, c] = triangle.map(point);
        let middle = (a + b + c) / 3.0;
        let off = middle - centre;
        let out = (off - up * up.dot(off)).normalize_or(Vec3::X) + up;
        if (b - a).cross(c - a).dot(out) < 0.0 {
            triangle.swap(1, 2);
        }
    }
    // Each triangle of the band gets corners of its own, all three with the
    // texture place of its point on the edge. The texture is often in many
    // pieces, so two neighbors on the edge may lie far apart on it, and a
    // triangle drawn between them would smear the texture between them
    // across the band.
    let mut weights_of: std::collections::HashMap<u32, Vec<(usize, f32)>> =
        std::collections::HashMap::new();
    for (bone, moved) in &mesh.skin {
        for &(vertex, weight) in moved {
            weights_of.entry(vertex).or_default().push((*bone, weight));
        }
    }
    let mut own = Vec::with_capacity(made.len());
    let mut moved: std::collections::BTreeMap<usize, Vec<(u32, f32)>> =
        std::collections::BTreeMap::new();
    // The texture place of each of the edge's points, where the texture can
    // be read.
    let place = |at: u32| colors.and_then(|(uv1, _)| texture_place(mesh, uv1, at));
    // Each corner's normal leans out from the neck and up, the same for
    // corners at one place, so the band is shaded smoothly.
    let smooth = |point: Vec3| {
        let off = point - centre;
        ((off - up * up.dot(off)).normalize_or_zero() * 0.6 + up)
            .normalize_or(up)
            .to_array()
    };
    let point_of = |at: u32| Vec3::from_array(mesh.positions[at as usize]);
    // Each triangle's corners' texture sources, worked out before the band's
    // corners are added.
    let mut plans: Vec<[u32; 3]> = Vec::with_capacity(made.len());
    for triangle in &made {
        // The band continues the collar's texture inward. An edge's corner
        // takes its own point's texture place, and a ring's corner takes the
        // place of the triangle's edge point nearest to it. A triangle whose
        // two edge points lie on different pieces of the texture, far apart
        // on it, would smear the texture between them, so all three of its
        // corners take its first edge point's place. Without a texture to
        // read, the same holds for every triangle.
        // A row's corner continues the texture of its edge point.
        let in_column: Vec<u32> = triangle
            .iter()
            .copied()
            .filter(|at| column.contains_key(at))
            .collect();
        let mut edges: Vec<u32> = in_column.iter().map(|at| column[at]).collect();
        edges.dedup();
        let first_edge = edges.first().copied().unwrap_or(triangle[0]);
        let torn = colors.is_none()
            || edges.iter().any(|a| {
                edges.iter().any(|b| match (place(*a), place(*b)) {
                    (Some(pa), Some(pb)) => {
                        ((pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2)).sqrt() > TEXTURE_JUMP
                    }
                    _ => a != b,
                })
            });
        let source_of = |at: u32| {
            if torn {
                first_edge
            } else if let Some(edge) = column.get(&at) {
                *edge
            } else {
                (in_column.iter().copied())
                    .min_by(|a, b| {
                        point_of(*a)
                            .distance(point_of(at))
                            .total_cmp(&point_of(*b).distance(point_of(at)))
                    })
                    .map_or(first_edge, |nearest| column[&nearest])
            }
        };
        plans.push(triangle.map(source_of));
    }
    for (triangle, sources) in made.iter().zip(plans) {
        let mut corners = [0u32; 3];
        for (k, &at) in triangle.iter().enumerate() {
            let fresh = mesh.positions.len() as u32;
            let point = mesh.positions[at as usize];
            mesh.positions.push(point);
            mesh.normals.push(smooth(Vec3::from_array(point)));
            mesh.added.push((sources[k], sources[k], 0.0));
            for &(bone, weight) in weights_of.get(&at).map_or(&[][..], Vec::as_slice) {
                moved.entry(bone).or_default().push((fresh, weight));
            }
            corners[k] = fresh;
        }
        own.push(corners);
    }
    for (bone, vertices) in moved {
        match mesh.skin.iter_mut().find(|(known, _)| *known == bone) {
            Some((_, known)) => known.extend(vertices),
            None => mesh.skin.push((bone, vertices)),
        }
    }
    let count = own.len();
    if let Some(triangles) = &mut mesh.triangles {
        triangles.extend(own);
    }
    count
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
    rigged_at(project, body, weigher, work, None)
}

/// `rigged`, with the height of the game head's neck ring where `body` is
/// a body with its separate head joined on (`rigged_with_head`). A model
/// whose own neck is open already (`open_neck`) is then scaled so that its
/// neck stands at that height, rather than so that its top stands at the
/// top of the game's head. A model with no head would otherwise be
/// stretched to the height of a body with its head on.
fn rigged_at(
    project: &ModelProject,
    body: &ModelIr,
    weigher: Weigher,
    work: &Path,
    neck: Option<f32>,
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
    let model_triangles: Vec<Vec<[u32; 3]>> = (model.meshes.iter())
        .map(|mesh| mesh.indices.as_chunks::<3>().0.to_vec())
        .collect();
    let matched_neck = neck.filter(|ring| *ring > body_low.z).and_then(|ring| {
        let own = open_neck(&meshes, &model_triangles, (low, high))?;
        (own > low.z).then_some((ring, own))
    });
    let scale = match matched_neck {
        Some((ring, own)) => (ring - body_low.z) / (own - low.z),
        None => height / (high.z - low.z),
    };
    let matched_neck = matched_neck.map(|(ring, _)| ring);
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
        animation_scale: body.animation_scale,
        takes: Vec::new(),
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
        matched_neck,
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
    // The game head's neck ring, where the model's own neck is matched if
    // it is open already.
    let (ring_centre, _, _) = neck_plane(head, mat(&body.nodes[hook].world));
    let (rig, mut said) = rigged_at(project, &joined, weigher, work, Some(ring_centre.z))?;
    // With the joints kept, the cut builds both skeletons from the kept
    // places, as the rig wrote them for the body and its head as one.
    let kept_models;
    let (body, head) = match project.keep_joints {
        false => (body, head),
        true => {
            let rest: Vec<Mat4> = joined.nodes.iter().map(|node| mat(&node.world)).collect();
            let places = kept_places(&joined.nodes, &rest, &project.fits);
            let place_of = |name: &str| {
                (joined.nodes.iter())
                    .position(|node| node.name.eq_ignore_ascii_case(name))
                    .map(|at| places[at])
            };
            let kept_body = moved_to(body, &place_of, Mat4::IDENTITY);
            let hook_place = mat(&kept_body.nodes[hook].world);
            let kept_head = moved_to(head, &place_of, hook_place);
            kept_models = (kept_body, kept_head);
            (&kept_models.0, &kept_models.1)
        }
    };
    said.body = format!("{} with the head {}", body.name, head.name);
    // The model's triangles, as the rig's meshes have them.
    let source = crate::import(&project.source_path())?;
    let triangles: Vec<Vec<[u32; 3]>> = (source.model.meshes.iter())
        .map(|mesh| mesh.indices.as_chunks::<3>().0.to_vec())
        .collect();
    let (body_rig, head_rig, counts) = cut_at_neck(
        &rig,
        (body, head),
        &triangles,
        (hook, part == HeadPart::Keep, project.fit_neck),
        &source,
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

/// `model` with each node that `place_of` gives a place for (by its name,
/// in the space `base` stands in) moved there. Each node keeps its turn,
/// and its place in its parent's space follows. A node `place_of` gives no
/// place for keeps its place in its parent's space.
fn moved_to(model: &ModelIr, place_of: &dyn Fn(&str) -> Option<Mat4>, base: Mat4) -> ModelIr {
    let mut moved = model.clone();
    let back = base.inverse();
    let mut worlds: Vec<Mat4> = Vec::with_capacity(model.nodes.len());
    for (index, node) in model.nodes.iter().enumerate() {
        let above = node.parent.and_then(|parent| worlds.get(parent).copied());
        let own = mat(&node.world);
        let world = match place_of(&node.name).filter(|_| index > 0) {
            Some(place) => {
                let (_, turn, _) = own.to_scale_rotation_translation();
                Mat4::from_rotation_translation(turn, (back * place).w_axis.truncate())
            }
            // A node with no place of its own stays where its parent's
            // move puts it.
            None => match (above, node.parent) {
                (Some(above), Some(parent)) => {
                    above * mat(&model.nodes[parent].world).inverse() * own
                }
                _ => own,
            },
        };
        if let Some(above) = above {
            moved.nodes[index].translation = (above.inverse() * world).w_axis.truncate().to_array();
        }
        let columns = world.to_cols_array_2d();
        let mut rows = moved.nodes[index].world;
        for (column, values) in columns.iter().enumerate() {
            for (row, value) in values.iter().enumerate() {
                rows[row][column] = *value;
            }
        }
        moved.nodes[index].world = rows;
        worlds.push(world);
    }
    moved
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
/// (`neck_plane`), in a joined piece that follows the head's bone and
/// comes near the neck. A triangle that crosses the plane is
/// cut in two along it, with new vertices whose places, normals, weights
/// and texture places are blended (`RigMesh::added`). A weight on a node the part's
/// skeleton has not goes to its nearest node above that the part has.
fn cut_at_neck(
    rig: &crate::fbx::Rig,
    (body, head): (&ModelIr, &ModelIr),
    triangles: &[Vec<[u32; 3]>],
    (hook, fit_neck, bend): (usize, bool, bool),
    source: &crate::Imported,
) -> Result<(crate::fbx::Rig, crate::fbx::Rig, (usize, usize)), String> {
    use crate::fbx::{Rig, RigMesh};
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
    // How far a point stands from the neck's middle, along the plane.
    let across = |point: Vec3| {
        let off = point - centre;
        (off - up * up.dot(off)).length()
    };
    // The ring's widest reach from its middle, along the plane.
    let ring_reach = ring.iter().map(|at| across(*at)).fold(0.0_f32, f32::max);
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
        let triangles = triangles.get(number).cloned().unwrap_or_else(Vec::new);
        let (mut to_body, mut to_head) = (Vec::new(), Vec::new());
        // Each triangle's part above the plane and its part below it.
        let mut pieces: Vec<(Vec<u32>, Vec<u32>)> = Vec::new();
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
            pieces.push((upper, lower));
        }
        // The parts above the plane, joined where they touch (points at one
        // place count as one, across a seam of the texture). A joined piece
        // that holds a point following the head's own bone most, and comes
        // close to the neck, is the head's, whole: the model's head, its
        // helmet's rim, and the neck under it. Any other piece is the
        // body's, as a shoulder pad that rises above the neck line, whatever
        // share of it the neck's or the head's bones move.
        let key = |point: Vec3| (point * 1000.0).round().as_ivec3().to_array();
        let mut root_of: std::collections::HashMap<[i32; 3], [i32; 3]> =
            std::collections::HashMap::new();
        fn find(
            root_of: &mut std::collections::HashMap<[i32; 3], [i32; 3]>,
            at: [i32; 3],
        ) -> [i32; 3] {
            let mut root = at;
            while let Some(&up) = root_of.get(&root) {
                if up == root {
                    break;
                }
                root = up;
            }
            root_of.insert(at, root);
            root
        }
        for (upper, _) in &pieces {
            let keys: Vec<[i32; 3]> = upper
                .iter()
                .map(|&corner| key(positions[corner as usize]))
                .collect();
            for &at in &keys {
                root_of.entry(at).or_insert(at);
            }
            for pair in keys.windows(2) {
                let (a, b) = (find(&mut root_of, pair[0]), find(&mut root_of, pair[1]));
                if a != b {
                    root_of.insert(b, a);
                }
            }
        }
        let head_node = (rig.nodes.iter()).position(|node| node.0.eq_ignore_ascii_case(HEAD));
        let follows_head = |found: &[(usize, f32)]| {
            (found.iter())
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .is_some_and(|(bone, _)| Some(*bone) == head_node)
        };
        // A joined piece is the head's where it holds a point that follows
        // the head's bone most and comes close to the neck: a head sits on
        // its neck, and a shoulder pad stands away from it.
        let mut follows: std::collections::HashSet<[i32; 3]> = std::collections::HashSet::new();
        let mut touches: std::collections::HashSet<[i32; 3]> = std::collections::HashSet::new();
        for (upper, _) in &pieces {
            for &corner in upper {
                let point = positions[corner as usize];
                let root = find(&mut root_of, key(point));
                if corner < source && follows_head(&weights[corner as usize]) {
                    follows.insert(root);
                }
                if across(point) < ring_reach * NECK_NEAR {
                    touches.insert(root);
                }
            }
        }
        let headed: std::collections::HashSet<[i32; 3]> =
            follows.intersection(&touches).copied().collect();
        let fan = |polygon: &[u32], into: &mut Vec<[u32; 3]>| {
            for at in 1..polygon.len().saturating_sub(1) {
                into.push([polygon[0], polygon[at], polygon[at + 1]]);
            }
        };
        for (upper, lower) in &pieces {
            let own: Vec<u32> = upper
                .iter()
                .copied()
                .filter(|&corner| corner < source)
                .collect();
            let in_headed = (upper.first()).is_some_and(|&corner| {
                headed.contains(&find(&mut root_of, key(positions[corner as usize])))
            });
            // Where the game's head stays, a part above the neck line that
            // stands close around the neck goes with the head too: a sliver
            // of the model's collar would stick up through the game's neck.
            let near_neck = fit_neck
                && !own.is_empty()
                && own
                    .iter()
                    .all(|&corner| across(positions[corner as usize]) < ring_reach * NECK_NEAR);
            if in_headed || near_neck {
                fan(upper, &mut to_head);
            } else {
                fan(upper, &mut to_body);
            }
            fan(lower, &mut to_body);
        }
        body_count += to_body.len();
        head_count += to_head.len();
        // Where the game's head stays on the new body, the body's neck
        // closes in on the head's neck ring, so no gap or edge stands out
        // around it (`conform_neck`).
        if fit_neck && bend {
            conform_neck(
                &mut positions,
                &to_body,
                (centre, up, &ring),
                (ring_reach, NECK_ROOM),
            );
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
    // Where the game's head stays, a model with no head of its own above
    // the neck line, as one whose neck is open already, loses nothing.
    if head_count == 0 && !fit_neck {
        return Err(
            "The model has no head above the game head's neck line, so no new head can be made \
             from it. Choose Keep the game's head. If the model has a head, turn it to face +Y \
             first."
                .into(),
        );
    }
    // Where the game's head stays, a band joins the body's edge at the cut
    // to the game head's neck ring, so no gap between them shows the inside
    // of the body. It goes into the mesh that holds most of the cut's edge.
    if fit_neck && bend {
        // The band's inner edge follows the body's neck. A player's body has
        // no neck of its own, as its head brings it: the band then follows
        // the node the head hangs from, the one above the headhook.
        let named =
            |name: &str| (body_nodes.iter()).position(|node| node.0.eq_ignore_ascii_case(name));
        let neck = ["neck_g", "necklwr_g", HEAD]
            .iter()
            .find_map(|name| named(name))
            .or_else(|| named(HEAD_HOOK).and_then(|at| body_nodes[at].1));
        let edges: Vec<usize> = (body_meshes.iter())
            .map(|mesh| cut_edge(mesh, (centre, up), ring_reach).len())
            .collect();
        let most = (0..edges.len()).max_by_key(|&at| edges[at]);
        if let (Some(neck), Some(at)) = (neck, most)
            && edges[at] >= 3
        {
            // The mesh's texture places and its color texture, for the
            // band's color.
            let colors = (source.model.meshes.get(at)).and_then(|mesh| {
                let texture = source.textures.get(mesh.texture.as_ref()?)?;
                let pixels = texture.mips.first()?;
                Some((
                    mesh.uv1.as_slice(),
                    (texture.width, texture.height, pixels.as_slice()),
                ))
            });
            bridge_neck(
                &mut body_meshes[at],
                (centre, up, &ring),
                (ring_reach, neck),
                colors,
            );
        }
    }
    let body_rig = Rig {
        nodes: body_nodes,
        supermodel: body.supermodel.clone(),
        animation_root: crate::fbx::animation_root_name(body),
        animation_scale: body.animation_scale,
        takes: Vec::new(),
        meshes: body_meshes,
    };
    let head_rig = Rig {
        nodes: head_nodes,
        supermodel: head.supermodel.clone(),
        animation_root: crate::fbx::animation_root_name(head),
        animation_scale: head.animation_scale,
        takes: Vec::new(),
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

    /// The bridge at the neck (`bridge_neck`): a short tube 0.1 m wide,
    /// open at its top at the plane, is joined to a ring of 8 points 0.07 m
    /// wide. The band is 3 cm wide, so it is split into 3 rows: 48 triangles
    /// between the rows of 12 points, and 12 + 8 = 20 to the ring. With no
    /// texture, each triangle's three corners take one point's texture
    /// place. The ring's corners follow the neck alone, and the rows' corners
    /// follow it partly. Every triangle faces outward and up.
    #[test]
    fn the_bridge_joins_the_cut_to_the_ring() {
        let sides = 12u32;
        let mut positions = Vec::new();
        for z in [-0.1_f32, 0.0] {
            for side in 0..sides {
                let angle = side as f32 / sides as f32 * std::f32::consts::TAU;
                positions.push([0.1 * angle.cos(), 0.1 * angle.sin(), z]);
            }
        }
        let mut triangles = Vec::new();
        for side in 0..sides {
            let (a, b) = (side, (side + 1) % sides);
            triangles.push([a, b, b + sides]);
            triangles.push([a, b + sides, a + sides]);
        }
        let count = positions.len();
        let mut mesh = RigMesh {
            positions,
            normals: vec![[1.0, 0.0, 0.0]; count],
            // Every point of the tube follows the chest (node 2).
            skin: vec![(2, (0..count as u32).map(|at| (at, 1.0)).collect())],
            triangles: Some(triangles),
            added: Vec::new(),
        };
        let ring: Vec<Vec3> = (0..8)
            .map(|at| {
                let angle = at as f32 / 8.0 * std::f32::consts::TAU + 0.1;
                Vec3::new(0.07 * angle.cos(), 0.07 * angle.sin(), 0.0)
            })
            .collect();
        let neck = 5;
        let made = bridge_neck(&mut mesh, (Vec3::ZERO, Vec3::Z, &ring), (0.07, neck), None);
        // The band is 3 cm wide, so it has 3 rows: 2 rows of quads of 12
        // edge points, 48 triangles, and 12 + 8 = 20 to the ring.
        assert_eq!(made, 2 * 2 * 12 + 20);
        // The ring's 8 points, the 2 inner rows' 24, then 3 corners of its
        // own for each triangle.
        assert_eq!(mesh.positions.len(), count + 8 + 24 + 3 * made);
        assert_eq!(mesh.added.len(), 8 + 24 + 3 * made);
        // Each corner on the ring follows the neck alone, and each corner
        // of an inner row follows it partly.
        let follows = &mesh.skin.iter().find(|(bone, _)| *bone == neck).unwrap().1;
        for &(at, weight) in follows {
            let reach = Vec3::from_array(mesh.positions[at as usize])
                .truncate()
                .length();
            if (reach - 0.07).abs() < 1e-4 {
                assert!((weight - 1.0).abs() < 1e-5, "{weight}");
            } else {
                assert!(weight > 0.0 && weight < 1.0, "{reach} {weight}");
            }
        }
        // Each triangle's three corners take one texture place, a point of
        // the edge's.
        let band = &mesh.added[8 + 24..];
        for three in band.chunks(3) {
            assert!(three.iter().all(|place| *place == three[0]), "{three:?}");
            assert!((three[0].0 as usize) < count, "{three:?}");
        }
        let triangles = mesh.triangles.as_ref().unwrap();
        for corners in &triangles[triangles.len() - made..] {
            let [a, b, c] = corners.map(|at| Vec3::from_array(mesh.positions[at as usize]));
            let middle = (a + b + c) / 3.0;
            let out = Vec3::new(middle.x, middle.y, 0.0).normalize() + Vec3::Z;
            assert!((b - a).cross(c - a).dot(out) > 0.0, "{corners:?}");
        }
    }

    /// The bend at the neck (`conform_neck`). A tube 0.1 m wide, open at
    /// its top at the cut, with rings of 16 points every 2 cm down to 0.3 m,
    /// meets a ring 0.07 m wide. Its top closes in to the ring's reach times
    /// `NECK_ROOM`, 3 cm in. The rings below close in less and less, smoothly
    /// (each no more than the one above it), and the rings from
    /// `CONFORM_DEPTH` down do not move.
    #[test]
    fn the_bend_closes_the_collar_on_the_neck() {
        let (sides, rows) = (16u32, 16u32);
        let mut positions = Vec::new();
        for row in 0..rows {
            for side in 0..sides {
                let angle = side as f32 / sides as f32 * std::f32::consts::TAU;
                positions.push(Vec3::new(
                    0.1 * angle.cos(),
                    0.1 * angle.sin(),
                    -0.02 * row as f32,
                ));
            }
        }
        let mut triangles = Vec::new();
        for row in 0..rows - 1 {
            for side in 0..sides {
                let (a, b) = (row * sides + side, row * sides + (side + 1) % sides);
                triangles.push([a, b, b + sides]);
                triangles.push([a, b + sides, a + sides]);
            }
        }
        let ring: Vec<Vec3> = (0..24)
            .map(|at| {
                let angle = at as f32 / 24.0 * std::f32::consts::TAU;
                Vec3::new(0.07 * angle.cos(), 0.07 * angle.sin(), 0.0)
            })
            .collect();
        conform_neck(
            &mut positions,
            &triangles,
            (Vec3::ZERO, Vec3::Z, &ring),
            (0.07, NECK_ROOM),
        );
        let reach_of = |row: u32| {
            (0..sides)
                .map(|side| positions[(row * sides + side) as usize].truncate().length())
                .fold(0.0_f32, f32::max)
        };
        assert!(
            (reach_of(0) - 0.07 * NECK_ROOM).abs() < 2e-3,
            "the top reaches {}",
            reach_of(0)
        );
        for row in 1..rows {
            assert!(reach_of(row) >= reach_of(row - 1) - 1e-5, "row {row}");
            if -0.02 * row as f32 <= -CONFORM_DEPTH {
                assert!((reach_of(row) - 0.1).abs() < 1e-5, "row {row} moved");
            }
        }
    }

    /// The band joins a collar's outer face alone (`bridge_neck`). A collar
    /// 5 mm thick is two tubes cut at the plane, 0.1 m and 0.095 m wide, each
    /// with an open top edge of 12 points. The band's corners stand on the
    /// outer tube's edge or on the ring, never on the inner tube's edge, so
    /// the collar's rim does not stand out past the band.
    #[test]
    fn the_bridge_joins_the_outer_face_of_a_collar() {
        let sides = 12u32;
        let mut positions = Vec::new();
        let mut triangles = Vec::new();
        for radius in [0.1_f32, 0.095] {
            let at = positions.len() as u32;
            for z in [-0.1_f32, 0.0] {
                for side in 0..sides {
                    let angle = side as f32 / sides as f32 * std::f32::consts::TAU;
                    positions.push([radius * angle.cos(), radius * angle.sin(), z]);
                }
            }
            for side in 0..sides {
                let (a, b) = (at + side, at + (side + 1) % sides);
                triangles.push([a, b, b + sides]);
                triangles.push([a, b + sides, a + sides]);
            }
        }
        let count = positions.len();
        let mut mesh = RigMesh {
            positions,
            normals: vec![[1.0, 0.0, 0.0]; count],
            skin: Vec::new(),
            triangles: Some(triangles),
            added: Vec::new(),
        };
        let ring: Vec<Vec3> = (0..8)
            .map(|at| {
                let angle = at as f32 / 8.0 * std::f32::consts::TAU + 0.1;
                Vec3::new(0.07 * angle.cos(), 0.07 * angle.sin(), 0.0)
            })
            .collect();
        let made = bridge_neck(&mut mesh, (Vec3::ZERO, Vec3::Z, &ring), (0.07, 5), None);
        assert_eq!(made, 2 * 2 * 12 + 20);
        let band =
            &mesh.triangles.as_ref().unwrap()[mesh.triangles.as_ref().unwrap().len() - made..];
        for corners in band {
            for at in corners {
                let point = Vec3::from_array(mesh.positions[*at as usize]);
                let reach = point.truncate().length();
                // The outer tube's edge, the ring, or a row between them.
                assert!(
                    (0.07 - 1e-4..=0.1 + 1e-4).contains(&reach) && !(reach - 0.095).abs().lt(&1e-4),
                    "a corner stands {reach} m out"
                );
            }
        }
    }

    /// The band's texture (`bridge_neck` with a texture). The tube's 12 top
    /// points take texture places along one row: the first 6 close
    /// together, the other 6 far off, on another piece of the texture. Each
    /// edge corner of a triangle within one piece takes its own point's
    /// place, and so does each corner of a row below that point. Each ring
    /// corner takes the place of one of its triangle's edge points. No
    /// triangle mixes places of the two pieces, and most of the band does
    /// not take one place for all three corners.
    #[test]
    fn the_bridge_continues_the_texture_of_the_edge() {
        let sides = 12u32;
        let mut positions = Vec::new();
        for z in [-0.1_f32, 0.0] {
            for side in 0..sides {
                let angle = side as f32 / sides as f32 * std::f32::consts::TAU;
                positions.push([0.1 * angle.cos(), 0.1 * angle.sin(), z]);
            }
        }
        let mut triangles = Vec::new();
        for side in 0..sides {
            let (a, b) = (side, (side + 1) % sides);
            triangles.push([a, b, b + sides]);
            triangles.push([a, b + sides, a + sides]);
        }
        let count = positions.len();
        let mut mesh = RigMesh {
            positions,
            normals: vec![[1.0, 0.0, 0.0]; count],
            skin: Vec::new(),
            triangles: Some(triangles),
            added: Vec::new(),
        };
        let ring: Vec<Vec3> = (0..8)
            .map(|at| {
                let angle = at as f32 / 8.0 * std::f32::consts::TAU + 0.1;
                Vec3::new(0.07 * angle.cos(), 0.07 * angle.sin(), 0.0)
            })
            .collect();
        let mut uv1 = vec![[0.0, 0.0]; count];
        for side in 0..sides as usize {
            let u = if side < 6 {
                0.1 + 0.01 * side as f32
            } else {
                0.8 + 0.01 * side as f32
            };
            uv1[sides as usize + side] = [u, 0.5];
        }
        let pixels = vec![128u8; 4 * 4];
        let made = bridge_neck(
            &mut mesh,
            (Vec3::ZERO, Vec3::Z, &ring),
            (0.07, 5),
            Some((&uv1, (2, 2, &pixels))),
        );
        assert_eq!(made, 2 * 2 * 12 + 20);
        let band =
            &mesh.triangles.as_ref().unwrap()[mesh.triangles.as_ref().unwrap().len() - made..];
        let uv = |place: u32| uv1[place as usize];
        let (mut textured, mut torn) = (0, 0);
        for corners in band {
            let places = corners.map(|at| mesh.added[at as usize - count].0);
            // Each corner takes the place of an edge point.
            assert!(
                places
                    .iter()
                    .all(|place| (sides..2 * sides).contains(place)),
                "{places:?}"
            );
            // A triangle's places lie on one piece of the texture.
            for a in places {
                for b in places {
                    assert!((uv(a)[0] - uv(b)[0]).abs() <= TEXTURE_JUMP, "{places:?}");
                }
            }
            if places.iter().all(|place| *place == places[0]) {
                torn += 1;
            } else {
                textured += 1;
            }
        }
        // Most of the band continues the texture, and the triangles where
        // the two pieces meet take one place.
        assert!(textured > torn, "{textured} textured, {torn} of one place");
    }
}
