//! Models written as binary FBX 7.4, for Blender and other programs
//! (`docs/LEVEL-EDIT.md`, "Exporting to FBX").
//!
//! A binary FBX file is a tree of records. Each record has a name, a list
//! of values (numbers, strings, raw bytes, or arrays of numbers) and the
//! records nested in it. `Record` builds such a tree and `binary` writes it
//! as the format lays it out: a 27-byte header, the top-level records, an
//! empty record that ends them, and a footer.
//!
//! On top of that tree an FBX scene is a set of objects (models, meshes,
//! materials, textures and videos) and the links between them. `Scene`
//! holds what kjk writes: nodes in a tree, each with its place and turn
//! and perhaps a mesh, and materials with their maps. `Scene::fbx` lays it
//! out as the objects and links that ufbx and Blender read.
//!
//! The scene is in meters with Z up and X to the right, as the KOTOR games
//! are. The file says so (`UnitScaleFactor` 100, `UpAxis` 2), so Blender
//! shows a model at its true size, the right way up. Texture places count
//! up from the image's bottom row, as FBX keeps them, and the textures are
//! PNG files beside the model, written top row first.

use std::collections::BTreeMap;

use asset_odyssey::model::ModelIr;
use asset_odyssey::texture::TextureIr;

use crate::MapKind;
use crate::project::ModelProject;

/// The FBX version written: 7.4, which ufbx and Blender read.
const VERSION: u32 = 7400;
/// What the file says made it.
const CREATOR: &str = "kjk model workbench";

/// A value of a record.
#[derive(Debug, Clone)]
enum Value {
    Bool(bool),
    I32(i32),
    I64(i64),
    F64(f64),
    Text(String),
    Raw(Vec<u8>),
    I32s(Vec<i32>),
    I64s(Vec<i64>),
    F32s(Vec<f32>),
    F64s(Vec<f64>),
}

impl From<&str> for Value {
    fn from(text: &str) -> Value {
        Value::Text(text.to_string())
    }
}

impl From<String> for Value {
    fn from(text: String) -> Value {
        Value::Text(text)
    }
}

impl From<i32> for Value {
    fn from(number: i32) -> Value {
        Value::I32(number)
    }
}

impl From<i64> for Value {
    fn from(number: i64) -> Value {
        Value::I64(number)
    }
}

impl From<f64> for Value {
    fn from(number: f64) -> Value {
        Value::F64(number)
    }
}

/// A record of the tree: its name, its values and the records nested in it.
#[derive(Debug, Clone)]
struct Record {
    name: &'static str,
    values: Vec<Value>,
    nested: Vec<Record>,
}

impl Record {
    fn new(name: &'static str, values: Vec<Value>) -> Record {
        Record {
            name,
            values,
            nested: Vec::new(),
        }
    }

    fn with(mut self, nested: Record) -> Record {
        self.nested.push(nested);
        self
    }

    fn with_all(mut self, nested: impl IntoIterator<Item = Record>) -> Record {
        self.nested.extend(nested);
        self
    }
}

/// A record holding one value.
fn one(name: &'static str, value: impl Into<Value>) -> Record {
    Record::new(name, vec![value.into()])
}

/// A property of a `Properties70` record: its name, its type as FBX names
/// it twice, its flags, and its values.
fn property(name: &str, kind: &str, label: &str, values: Vec<Value>) -> Record {
    let mut all: Vec<Value> = vec![name.into(), kind.into(), label.into(), "A".into()];
    all.extend(values);
    Record::new("P", all)
}

/// A property that is not animated (no `A` flag), as the scene's settings
/// are.
fn setting(name: &str, kind: &str, label: &str, value: Value) -> Record {
    Record::new(
        "P",
        vec![name.into(), kind.into(), label.into(), "".into(), value],
    )
}

/// Three numbers as a property's values.
fn three(values: [f64; 3]) -> Vec<Value> {
    values.into_iter().map(Value::F64).collect()
}

// The binary layout.

/// The array values longer than this many bytes are compressed with zlib.
const COMPRESS_FROM: usize = 1024;
/// An FBX key's flags for a linear key (`eInterpolationLinear`).
const LINEAR_KEYS: i32 = 0x0000_0004;

fn put_value(out: &mut Vec<u8>, value: &Value) {
    let array = |out: &mut Vec<u8>, kind: u8, count: usize, bytes: Vec<u8>| {
        out.push(kind);
        out.extend_from_slice(&(count as u32).to_le_bytes());
        if bytes.len() > COMPRESS_FROM {
            let packed = miniz_oxide::deflate::compress_to_vec_zlib(&bytes, 6);
            out.extend_from_slice(&1u32.to_le_bytes());
            out.extend_from_slice(&(packed.len() as u32).to_le_bytes());
            out.extend_from_slice(&packed);
        } else {
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            out.extend_from_slice(&bytes);
        }
    };
    match value {
        Value::Bool(on) => {
            out.push(b'C');
            out.push(u8::from(*on));
        }
        Value::I32(number) => {
            out.push(b'I');
            out.extend_from_slice(&number.to_le_bytes());
        }
        Value::I64(number) => {
            out.push(b'L');
            out.extend_from_slice(&number.to_le_bytes());
        }
        Value::F64(number) => {
            out.push(b'D');
            out.extend_from_slice(&number.to_le_bytes());
        }
        Value::Text(text) => {
            out.push(b'S');
            out.extend_from_slice(&(text.len() as u32).to_le_bytes());
            out.extend_from_slice(text.as_bytes());
        }
        Value::Raw(bytes) => {
            out.push(b'R');
            out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            out.extend_from_slice(bytes);
        }
        Value::I32s(numbers) => {
            let bytes = numbers
                .iter()
                .flat_map(|number| number.to_le_bytes())
                .collect();
            array(out, b'i', numbers.len(), bytes);
        }
        Value::F64s(numbers) => {
            let bytes = numbers
                .iter()
                .flat_map(|number| number.to_le_bytes())
                .collect();
            array(out, b'd', numbers.len(), bytes);
        }
        Value::I64s(numbers) => {
            let bytes = numbers
                .iter()
                .flat_map(|number| number.to_le_bytes())
                .collect();
            array(out, b'l', numbers.len(), bytes);
        }
        Value::F32s(numbers) => {
            let bytes = numbers
                .iter()
                .flat_map(|number| number.to_le_bytes())
                .collect();
            array(out, b'f', numbers.len(), bytes);
        }
    }
}

/// The empty record that ends a list of nested records: 13 zero bytes in
/// FBX 7.4.
const END: [u8; 13] = [0; 13];

/// `record` written at the end of `out`: its end's offset, its values'
/// count and length, its name, its values, then its nested records and the
/// empty record that ends them. A record with neither values nor nested
/// records is ended the same way.
fn put_record(out: &mut Vec<u8>, record: &Record) {
    let start = out.len();
    out.extend_from_slice(&[0; 12]);
    out.push(record.name.len() as u8);
    out.extend_from_slice(record.name.as_bytes());
    let values_start = out.len();
    for value in &record.values {
        put_value(out, value);
    }
    let values_length = out.len() - values_start;
    for nested in &record.nested {
        put_record(out, nested);
    }
    if !record.nested.is_empty() || record.values.is_empty() {
        out.extend_from_slice(&END);
    }
    let end = out.len() as u32;
    out[start..start + 4].copy_from_slice(&end.to_le_bytes());
    out[start + 4..start + 8].copy_from_slice(&(record.values.len() as u32).to_le_bytes());
    out[start + 8..start + 12].copy_from_slice(&(values_length as u32).to_le_bytes());
}

/// The bytes the FBX footer ends with, after the version and its padding.
const FOOTER_MAGIC: [u8; 16] = [
    0xf8, 0x5a, 0x8c, 0x6a, 0xde, 0xf5, 0xd9, 0x7e, 0xec, 0xe9, 0x0c, 0xe3, 0x75, 0x8f, 0x29, 0x0b,
];

/// The top-level `records` as a binary FBX 7.4 file.
fn binary(records: &[Record]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"Kaydara FBX Binary  \x00\x1a\x00");
    out.extend_from_slice(&VERSION.to_le_bytes());
    for record in records {
        put_record(&mut out, record);
    }
    out.extend_from_slice(&END);
    // The footer: an identifying block, padding to a multiple of 16 bytes,
    // the version, 120 zero bytes and the closing bytes.
    out.extend_from_slice(&[0xfa, 0xbc, 0xab, 0x09, 0xd0, 0xc8, 0xd4, 0x66]);
    out.extend_from_slice(&[0xb1, 0x76, 0xfb, 0x83, 0x1c, 0xf7, 0x26, 0x7e]);
    let pad = (16 - out.len() % 16) % 16;
    out.extend(std::iter::repeat_n(0u8, if pad == 0 { 16 } else { pad }));
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&[0; 120]);
    out.extend_from_slice(&FOOTER_MAGIC);
    out
}

// The scene.

/// A mesh of a node: its vertices, each with a normal and one or two
/// texture places, its triangles, and its material (an index into
/// `Scene::materials`). Texture places count up from the image's bottom
/// row, as FBX keeps them.
#[derive(Debug, Clone, Default)]
pub struct Mesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    /// A second set of texture places, such as a lightmap's. Empty when
    /// the mesh has none.
    pub uv2: Vec<[f32; 2]>,
    pub triangles: Vec<[u32; 3]>,
    pub material: usize,
    /// The bones that move the mesh's vertices: for each, its node (an
    /// index into `Scene::nodes`) and the vertices it moves with their
    /// weights. Empty for a mesh no bone moves. The scene's nodes as placed
    /// are the pose the mesh is bound in.
    pub skin: Vec<(usize, Vec<(u32, f32)>)>,
}

/// A node of the scene's tree: its name, its parent (an index into
/// `Scene::nodes`, before it), its place and turn (a quaternion, x y z w)
/// in its parent's space, and its mesh. A node without a mesh is an empty
/// object in Blender, such as a hook.
#[derive(Debug, Clone)]
pub struct Node {
    pub name: String,
    pub parent: Option<usize>,
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
    pub mesh: Option<Mesh>,
    /// kjk's own data on the node, as custom properties (`HOOK_ROLE`,
    /// `mesh_custom`).
    pub custom: Vec<(String, Custom)>,
    /// A bone of a skeleton: Blender makes it a bone of an armature.
    pub bone: bool,
}

/// A custom property's value, as Blender shows it on an object.
#[derive(Debug, Clone, PartialEq)]
pub enum Custom {
    Text(String),
    Int(i32),
    Number(f64),
}

/// The custom property that says what a node is to kjk, and its value for
/// a hook: an empty object the game finds by its name, such as
/// `bullethook`.
pub const ROLE: &str = "kjk_role";
pub const HOOK_ROLE: &str = "hook";
/// The role of any other empty node of a KOTOR model, such as a weapon
/// node (`rhand`) or a dummy (`impact`): one the game finds by its name, to
/// be kept under its bone.
pub const NODE_ROLE: &str = "node";
/// The custom property on a KOTOR model's own node that names its
/// supermodel, the model its animations come from (`s_female02` for K1's
/// Sith trooper), so a body rigged on it can name the same one.
pub const SUPERMODEL: &str = "kjk_supermodel";
/// The custom property on a KOTOR model's own node that names its
/// animation root, the node from which down the model takes its
/// supermodel's clip keys: `cutscenedummy` on K1's bodies, `neck_g` on
/// their heads. A head takes no keys above its neck, as it hangs on a body
/// that moves already.
pub const ANIMATION_ROOT: &str = "kjk_animation_root";
/// The custom property on a KOTOR model's own node that gives its
/// animation scale, where it is not 1: the game multiplies each clip's
/// place keys by it (1.06 on K1's Sith trooper). The clips written into
/// the file have it in their places already, and a clip read back is
/// divided by it again (`read_clips`).
pub const ANIMATION_SCALE: &str = "kjk_animation_scale";
/// The custom property on a KOTOR model's own node that names the game it
/// comes from, by its key (`k1` or `tsl`). Two games can have a supermodel
/// of one name with other clips, as K1's and TSL's `s_female02` do.
pub const GAME: &str = "kjk_game";

/// The name of `model`'s animation root: its highest animated node, where
/// there is one such node.
pub fn animation_root_name(model: &ModelIr) -> Option<String> {
    let tops: Vec<&str> = (model.nodes.iter())
        .filter(|node| node.animated)
        .filter(|node| {
            node.parent
                .is_none_or(|parent| !model.nodes[parent].animated)
        })
        .map(|node| node.name.as_str())
        .collect();
    match tops.as_slice() {
        [top] => Some(top.to_string()),
        _ => None,
    }
}
/// The custom properties of a mesh's KOTOR settings: its self-illumination
/// color (three numbers from 0 to 1, as text), its transparency hint, whether
/// it casts a shadow (1 or 0), and its alpha.
pub const SELF_ILLUM: &str = "kjk_self_illum";
pub const TRANSPARENCY_HINT: &str = "kjk_transparency_hint";
pub const SHADOW: &str = "kjk_shadow";
pub const ALPHA: &str = "kjk_alpha";

/// A KOTOR mesh's own settings, which FBX has no place for, as custom
/// properties.
pub fn mesh_custom(mesh: &asset_odyssey::model::MeshIr) -> Vec<(String, Custom)> {
    let [r, g, b] = mesh.self_illum;
    vec![
        (SELF_ILLUM.to_string(), Custom::Text(format!("{r} {g} {b}"))),
        (
            TRANSPARENCY_HINT.to_string(),
            Custom::Int(mesh.transparency_hint as i32),
        ),
        (SHADOW.to_string(), Custom::Int(i32::from(mesh.shadow))),
        (ALPHA.to_string(), Custom::Number(f64::from(mesh.alpha))),
    ]
}

/// A custom property as a user property of `Properties70`, which Blender
/// reads as a custom property of the object.
fn custom_property(name: &str, value: &Custom) -> Record {
    let (kind, label, value) = match value {
        Custom::Text(text) => ("KString", "", Value::Text(text.clone())),
        Custom::Int(number) => ("int", "Integer", Value::I32(*number)),
        Custom::Number(number) => ("double", "Number", Value::F64(*number)),
    };
    Record::new(
        "P",
        vec![name.into(), kind.into(), label.into(), "U".into(), value],
    )
}

/// A map of a material, and the FBX property that links it: its color,
/// normal, metallic or roughness map, as Blender's FBX writer and reader
/// name them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Color,
    Normal,
    Metallic,
    Roughness,
}

impl Slot {
    fn property(self) -> &'static str {
        match self {
            Slot::Color => "DiffuseColor",
            Slot::Normal => "NormalMap",
            Slot::Metallic => "ReflectionFactor",
            Slot::Roughness => "ShininessExponent",
        }
    }

    /// The slot a map of `kind` goes into, if any.
    pub fn of(kind: MapKind) -> Option<Slot> {
        match kind {
            MapKind::Color => Some(Slot::Color),
            MapKind::Normal => Some(Slot::Normal),
            MapKind::Metallic => Some(Slot::Metallic),
            MapKind::Roughness => Some(Slot::Roughness),
            MapKind::Other => None,
        }
    }
}

/// A material: its name, its color, and the file of each map it has, by
/// name beside the FBX file.
#[derive(Debug, Clone)]
pub struct Material {
    pub name: String,
    pub color: [f32; 3],
    pub maps: Vec<(Slot, String)>,
}

/// What kjk writes as FBX.
#[derive(Debug, Clone, Default)]
pub struct Scene {
    pub nodes: Vec<Node>,
    pub materials: Vec<Material>,
    /// The scene's animations, each an FBX animation stack, which Blender
    /// reads as an action of its own.
    pub takes: Vec<Take>,
}

/// One animation of a scene: a KOTOR clip as an FBX animation stack. Its
/// name, its length in seconds, and the keys of each node it moves.
#[derive(Debug, Clone, Default)]
pub struct Take {
    pub name: String,
    pub length: f32,
    pub tracks: Vec<TakeTrack>,
}

/// The keys of one node in a take: the node, by its name in the scene, and
/// its place and turn (a quaternion, x y z w) in its parent's space at each
/// key's time in seconds. A node with no place keys keeps its place, and
/// one with no turn keys keeps its turn.
#[derive(Debug, Clone, Default)]
pub struct TakeTrack {
    pub node: String,
    pub places: Vec<(f32, [f32; 3])>,
    pub turns: Vec<(f32, [f32; 4])>,
}

/// FBX's time mode of 30 frames a second (`eFrames30`).
const TIME_MODE_30: i32 = 6;

/// FBX counts time in ticks, this many to the second.
const TICKS_PER_SECOND: f64 = 46_186_158_000.0;

/// `seconds` as FBX's ticks. A time within a thousandth of a frame of a
/// whole frame, at 30 frames a second, is put on that frame. KOTOR keeps
/// its key times as 32-bit numbers, so a key on frame 22 reads as frame
/// 21.99999, and Blender, which bakes whole frames, would stop a frame
/// short of a clip that ends there.
fn ticks(seconds: f32) -> i64 {
    let frames = f64::from(seconds) * 30.0;
    let whole = frames.round();
    let frames = if (frames - whole).abs() < 1e-3 {
        whole
    } else {
        frames
    };
    (frames / 30.0 * TICKS_PER_SECOND).round() as i64
}

/// The takes of `clips` on `model`, a KOTOR body (`clip.bind`): for each
/// clip, each animated node of the model (`NodeIr::animated`), keyed on
/// every frame at 30 frames a second and at every time any node of the
/// clip has a key, with its place and turn in its parent's space as the
/// game poses it then (`AnimationIr::local`: the
/// rest place plus the clip's offset times the model's animation scale,
/// and the turn blended as the game blends it).
///
/// Every node is keyed at every one of these times, for three reasons.
/// FBX keeps turns as angles about X, Y and Z, and a reader that blends
/// those angles between two keys (as ufbx does) takes another path than
/// the game's, as much as half a turn off when an angle passes a quarter
/// turn. Blender blends a fast turn between two keys at another pace than
/// the game, 6 degrees apart where `whirlwind` spins half a turn in 7
/// frames, so a clip brought back unchanged would no longer match the
/// game's. And Blender poses a bone an action does not key as it stood
/// when the file was exported, so a node the clip leaves at rest is keyed
/// at rest, or it would carry another clip's pose into this one.
pub fn takes_of(
    model: &ModelIr,
    clips: &[std::sync::Arc<asset_odyssey::anim::AnimationIr>],
) -> Vec<Take> {
    let scale = model.animation_scale;
    (clips.iter())
        .map(|clip| {
            let bound = clip.bind(model);
            let length = clip.length.max(0.0);
            let mut times: Vec<f32> = (clip.tracks.iter())
                .flat_map(|track| {
                    (track.positions.iter().map(|(at, _)| *at))
                        .chain(track.orientations.iter().map(|(at, _)| *at))
                })
                .chain([0.0, length])
                .chain((0..=(length * 30.0 + 1e-3) as u32).map(|frame| frame as f32 / 30.0))
                .filter(|at| at.is_finite())
                .map(|at| at.clamp(0.0, length))
                .collect();
            times.sort_by(f32::total_cmp);
            times.dedup_by(|later, earlier| (*later - *earlier).abs() < 1e-4);
            let tracks = (model.nodes.iter().enumerate().skip(1))
                .filter(|(_, node)| node.animated)
                .map(|(n, node)| {
                    let rest = (node.translation, node.rotation);
                    let posed: Vec<(f32, Pose)> = (times.iter())
                        .map(|&at| (at, clip.local(bound[n], rest, scale, at)))
                        .collect();
                    TakeTrack {
                        node: node.name.clone(),
                        places: posed.iter().map(|(at, (place, _))| (*at, *place)).collect(),
                        turns: posed.iter().map(|(at, (_, turn))| (*at, *turn)).collect(),
                    }
                })
                .collect();
            Take {
                name: clip.name.clone(),
                length: clip.length,
                tracks,
            }
        })
        .collect()
}

/// A node's place and turn (x y z w) in its parent's space.
type Pose = ([f32; 3], [f32; 4]);

/// Euler angles in degrees, as `euler_degrees` gives them, for each of
/// `turns`, each angle moved by whole turns to lie within half a turn of
/// the one before it, so a curve does not jump a whole turn between keys.
fn smooth_eulers(turns: &[(f32, [f32; 4])]) -> Vec<[f64; 3]> {
    let mut out: Vec<[f64; 3]> = Vec::with_capacity(turns.len());
    for (_, turn) in turns {
        let mut angles = euler_degrees(*turn);
        if let Some(before) = out.last() {
            for axis in 0..3 {
                while angles[axis] - before[axis] > 180.0 {
                    angles[axis] -= 360.0;
                }
                while angles[axis] - before[axis] < -180.0 {
                    angles[axis] += 360.0;
                }
            }
        }
        out.push(angles);
    }
    out
}

/// A 4 × 4 matrix, rows first, its place in the last column.
type Matrix4 = [[f64; 4]; 4];

/// A turn (x y z w) then a place, as one matrix.
fn place_matrix(place: [f32; 3], [x, y, z, w]: [f32; 4]) -> Matrix4 {
    let [x, y, z, w] = [x, y, z, w].map(f64::from);
    let length = (x * x + y * y + z * z + w * w).sqrt().max(f64::EPSILON);
    let [x, y, z, w] = [x, y, z, w].map(|value| value / length);
    let [px, py, pz] = place.map(f64::from);
    [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y - w * z),
            2.0 * (x * z + w * y),
            px,
        ],
        [
            2.0 * (x * y + w * z),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - w * x),
            py,
        ],
        [
            2.0 * (x * z - w * y),
            2.0 * (y * z + w * x),
            1.0 - 2.0 * (x * x + y * y),
            pz,
        ],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn multiply(a: &Matrix4, b: &Matrix4) -> Matrix4 {
    let mut out = [[0.0; 4]; 4];
    for (row, out_row) in out.iter_mut().enumerate() {
        for (column, value) in out_row.iter_mut().enumerate() {
            *value = (0..4).map(|k| a[row][k] * b[k][column]).sum();
        }
    }
    out
}

/// The inverse of a matrix that only turns and moves: its turn
/// transposed, and its place turned back and negated.
fn rigid_inverse(m: &Matrix4) -> Matrix4 {
    let mut out = [[0.0; 4]; 4];
    for row in 0..3 {
        for column in 0..3 {
            out[row][column] = m[column][row];
        }
        out[row][3] = -(0..3).map(|k| m[k][row] * m[k][3]).sum::<f64>();
    }
    out[3][3] = 1.0;
    out
}

/// A matrix as FBX writes one: 16 numbers, a column at a time, so its place
/// is the 13th to the 15th.
fn columns(m: &Matrix4) -> Vec<f64> {
    (0..4)
        .flat_map(|column| (0..4).map(move |row| m[row][column]))
        .collect()
}

/// An object's name as FBX writes it: the name, two separator bytes, and
/// the object's class.
fn object_name(name: &str, class: &str) -> String {
    format!("{name}\u{0}\u{1}{class}")
}

/// A quaternion (x y z w) as FBX's rotation: degrees about X, then Y, then
/// Z (the turn is Z × Y × X).
fn euler_degrees([x, y, z, w]: [f32; 4]) -> [f64; 3] {
    let [x, y, z, w] = [x, y, z, w].map(f64::from);
    let length = (x * x + y * y + z * z + w * w).sqrt().max(f64::EPSILON);
    let [x, y, z, w] = [x, y, z, w].map(|value| value / length);
    let m20 = 2.0 * (x * z - w * y);
    let (about_x, about_y, about_z) = if m20.abs() < 0.999_999 {
        (
            (2.0 * (y * z + w * x)).atan2(1.0 - 2.0 * (x * x + y * y)),
            (-m20).asin(),
            (2.0 * (x * y + w * z)).atan2(1.0 - 2.0 * (y * y + z * z)),
        )
    } else {
        // Turned a quarter about Y: only X and Z together are known.
        (
            0.0,
            (-m20).signum() * std::f64::consts::FRAC_PI_2,
            (-2.0 * (x * y - w * z)).atan2(1.0 - 2.0 * (x * x + z * z)),
        )
    };
    [about_x, about_y, about_z].map(f64::to_degrees)
}

impl Scene {
    /// The scene as a binary FBX 7.4 file.
    pub fn fbx(&self) -> Vec<u8> {
        let mut next_id: i64 = 1_000_000;
        let mut id = || {
            next_id += 1;
            next_id
        };
        let mut objects = Vec::new();
        let mut links: Vec<Record> = Vec::new();
        let link = |child: i64, parent: i64| {
            Record::new("C", vec!["OO".into(), child.into(), parent.into()])
        };

        let material_ids: Vec<i64> = self.materials.iter().map(|_| id()).collect();
        let mut used_materials = vec![false; self.materials.len()];
        let mut counts: BTreeMap<&'static str, i32> = BTreeMap::new();
        let mut count = |kind: &'static str| *counts.entry(kind).or_insert(0) += 1;

        let node_ids: Vec<i64> = self.nodes.iter().map(|_| id()).collect();
        // Each node's place in the scene, its parents' turns and places
        // over its own: the pose a skinned mesh is bound in.
        let mut worlds: Vec<Matrix4> = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            let local = place_matrix(node.translation, node.rotation);
            let world = match node.parent.and_then(|parent| worlds.get(parent)) {
                Some(parent) => multiply(parent, &local),
                None => local,
            };
            worlds.push(world);
        }
        // The nodes of the bind pose, with their places.
        let mut bind_pose: Vec<(i64, Matrix4)> = Vec::new();
        for (at, node) in self.nodes.iter().enumerate() {
            let kind = match (&node.mesh, node.bone) {
                (Some(_), _) => "Mesh",
                (None, true) => "LimbNode",
                (None, false) => "Null",
            };
            let place = node.translation.map(f64::from);
            let turn = euler_degrees(node.rotation);
            objects.push(
                Record::new(
                    "Model",
                    vec![
                        node_ids[at].into(),
                        object_name(&node.name, "Model").into(),
                        kind.into(),
                    ],
                )
                .with(one("Version", 232))
                .with(
                    Record::new("Properties70", Vec::new())
                        .with_all([
                            property("Lcl Translation", "Lcl Translation", "", three(place)),
                            property("Lcl Rotation", "Lcl Rotation", "", three(turn)),
                            property("Lcl Scaling", "Lcl Scaling", "", three([1.0; 3])),
                        ])
                        .with_all(
                            (node.custom.iter()).map(|(name, value)| custom_property(name, value)),
                        ),
                )
                .with(Record::new("Shading", vec![Value::Bool(true)]))
                .with(one("Culling", "CullingOff")),
            );
            count("Model");
            let parent = node.parent.and_then(|parent| node_ids.get(parent).copied());
            links.push(link(node_ids[at], parent.unwrap_or(0)));
            if node.bone && node.mesh.is_none() {
                let attribute = id();
                objects.push(
                    Record::new(
                        "NodeAttribute",
                        vec![
                            attribute.into(),
                            object_name(&node.name, "NodeAttribute").into(),
                            "LimbNode".into(),
                        ],
                    )
                    .with(Record::new("Properties70", Vec::new()))
                    .with(one("TypeFlags", "Skeleton")),
                );
                count("NodeAttribute");
                links.push(link(attribute, node_ids[at]));
            }
            if let Some(mesh) = &node.mesh {
                let geometry = id();
                objects.push(geometry_record(geometry, &node.name, mesh));
                count("Geometry");
                links.push(link(geometry, node_ids[at]));
                if !mesh.skin.is_empty() {
                    // The skin: one cluster for each bone, holding the
                    // vertices it moves and their weights, and where the
                    // bone and the mesh stood when the mesh was bound.
                    let skin = id();
                    objects.push(
                        Record::new(
                            "Deformer",
                            vec![
                                skin.into(),
                                object_name(&node.name, "Deformer").into(),
                                "Skin".into(),
                            ],
                        )
                        .with(one("Version", 101))
                        .with(one("Link_DeformAcuracy", 50.0)),
                    );
                    count("Deformer");
                    links.push(link(skin, geometry));
                    bind_pose.push((node_ids[at], worlds[at]));
                    for (bone, weights) in &mesh.skin {
                        let cluster = id();
                        let bone_world = worlds[*bone];
                        let to_bone = multiply(&rigid_inverse(&bone_world), &worlds[at]);
                        objects.push(
                            Record::new(
                                "Deformer",
                                vec![
                                    cluster.into(),
                                    object_name(&self.nodes[*bone].name, "SubDeformer").into(),
                                    "Cluster".into(),
                                ],
                            )
                            .with(one("Version", 100))
                            .with(Record::new("UserData", vec!["".into(), "".into()]))
                            .with(Record::new(
                                "Indexes",
                                vec![Value::I32s(
                                    weights.iter().map(|(vertex, _)| *vertex as i32).collect(),
                                )],
                            ))
                            .with(Record::new(
                                "Weights",
                                vec![Value::F64s(
                                    weights
                                        .iter()
                                        .map(|(_, weight)| f64::from(*weight))
                                        .collect(),
                                )],
                            ))
                            .with(Record::new(
                                "Transform",
                                vec![Value::F64s(columns(&to_bone))],
                            ))
                            .with(Record::new(
                                "TransformLink",
                                vec![Value::F64s(columns(&bone_world))],
                            )),
                        );
                        count("Deformer");
                        links.push(link(cluster, skin));
                        links.push(link(node_ids[*bone], cluster));
                        if !bind_pose.iter().any(|(id, _)| *id == node_ids[*bone]) {
                            bind_pose.push((node_ids[*bone], bone_world));
                        }
                    }
                }
                if let Some(&material) = material_ids.get(mesh.material) {
                    links.push(link(material, node_ids[at]));
                    used_materials[mesh.material] = true;
                }
            }
        }

        for (at, material) in self.materials.iter().enumerate() {
            if !used_materials[at] {
                continue;
            }
            let [r, g, b] = material.color.map(f64::from);
            objects.push(
                Record::new(
                    "Material",
                    vec![
                        material_ids[at].into(),
                        object_name(&material.name, "Material").into(),
                        "".into(),
                    ],
                )
                .with(one("Version", 102))
                .with(one("ShadingModel", "phong"))
                .with(one("MultiLayer", 0))
                .with(Record::new("Properties70", Vec::new()).with_all([
                    property("DiffuseColor", "Color", "", three([r, g, b])),
                    property("DiffuseFactor", "Number", "", vec![1.0.into()]),
                ])),
            );
            count("Material");
            for (slot, file) in &material.maps {
                let (texture, video) = (id(), id());
                let stem = file
                    .rsplit_once('.')
                    .map_or(file.as_str(), |(stem, _)| stem);
                objects.push(
                    Record::new(
                        "Video",
                        vec![
                            video.into(),
                            object_name(stem, "Video").into(),
                            "Clip".into(),
                        ],
                    )
                    .with(one("Type", "Clip"))
                    .with(Record::new("Properties70", Vec::new()).with(setting(
                        "Path",
                        "KString",
                        "XRefUrl",
                        file.as_str().into(),
                    )))
                    .with(one("UseMipMap", 0))
                    .with(one("Filename", file.as_str()))
                    .with(one("RelativeFilename", file.as_str())),
                );
                count("Video");
                objects.push(
                    Record::new(
                        "Texture",
                        vec![
                            texture.into(),
                            object_name(stem, "Texture").into(),
                            "".into(),
                        ],
                    )
                    .with(one("Type", "TextureVideoClip"))
                    .with(one("Version", 202))
                    .with(one("TextureName", object_name(stem, "Texture")))
                    .with(Record::new("Properties70", Vec::new()).with(setting(
                        "UseMaterial",
                        "bool",
                        "",
                        Value::I32(1),
                    )))
                    .with(one("Media", object_name(stem, "Video")))
                    .with(one("FileName", file.as_str()))
                    .with(one("RelativeFilename", file.as_str()))
                    .with(Record::new(
                        "ModelUVTranslation",
                        vec![0.0.into(), 0.0.into()],
                    ))
                    .with(Record::new("ModelUVScaling", vec![1.0.into(), 1.0.into()]))
                    .with(one("Texture_Alpha_Source", "None"))
                    .with(Record::new(
                        "Cropping",
                        vec![0.into(), 0.into(), 0.into(), 0.into()],
                    )),
                );
                count("Texture");
                links.push(link(video, texture));
                links.push(Record::new(
                    "C",
                    vec![
                        "OP".into(),
                        texture.into(),
                        material_ids[at].into(),
                        slot.property().into(),
                    ],
                ));
            }
        }

        if !bind_pose.is_empty() {
            objects.push(
                Record::new(
                    "Pose",
                    vec![
                        id().into(),
                        object_name("BindPose", "Pose").into(),
                        "BindPose".into(),
                    ],
                )
                .with(one("Type", "BindPose"))
                .with(one("Version", 100))
                .with(one("NbPoseNodes", bind_pose.len() as i32))
                .with_all(bind_pose.iter().map(|(node, world)| {
                    Record::new("PoseNode", Vec::new())
                        .with(one("Node", *node))
                        .with(Record::new("Matrix", vec![Value::F64s(columns(world))]))
                })),
            );
            count("Pose");
        }
        // The takes: for each, an animation stack with one layer, and for
        // each node it moves, a curve node for its place and one for its
        // turn, each with a curve for X, Y and Z.
        for take in &self.takes {
            let stack = id();
            let layer = id();
            let stop = ticks(take.length);
            objects.push(
                Record::new(
                    "AnimationStack",
                    vec![
                        stack.into(),
                        object_name(&take.name, "AnimStack").into(),
                        "".into(),
                    ],
                )
                .with(Record::new("Properties70", Vec::new()).with_all([
                    setting("LocalStart", "KTime", "Time", Value::I64(0)),
                    setting("LocalStop", "KTime", "Time", Value::I64(stop)),
                    setting("ReferenceStart", "KTime", "Time", Value::I64(0)),
                    setting("ReferenceStop", "KTime", "Time", Value::I64(stop)),
                ])),
            );
            count("AnimationStack");
            objects.push(Record::new(
                "AnimationLayer",
                vec![
                    layer.into(),
                    object_name("BaseLayer", "AnimLayer").into(),
                    "".into(),
                ],
            ));
            count("AnimationLayer");
            links.push(link(layer, stack));
            for track in &take.tracks {
                let Some(node) = (self.nodes.iter())
                    .position(|node| node.name.eq_ignore_ascii_case(&track.node))
                else {
                    continue;
                };
                let places: Vec<(f32, [f64; 3])> = (track.places.iter())
                    .map(|(at, place)| (*at, place.map(f64::from)))
                    .collect();
                let eulers = smooth_eulers(&track.turns);
                let turns: Vec<(f32, [f64; 3])> = (track.turns.iter().zip(eulers))
                    .map(|((at, _), angles)| (*at, angles))
                    .collect();
                for (keys, short, property_name) in [
                    (places, "T", "Lcl Translation"),
                    (turns, "R", "Lcl Rotation"),
                ] {
                    if keys.is_empty() {
                        continue;
                    }
                    let curve_node = id();
                    let first = keys[0].1;
                    objects.push(
                        Record::new(
                            "AnimationCurveNode",
                            vec![
                                curve_node.into(),
                                object_name(short, "AnimCurveNode").into(),
                                "".into(),
                            ],
                        )
                        .with(
                            Record::new("Properties70", Vec::new()).with_all(
                                ["d|X", "d|Y", "d|Z"]
                                    .iter()
                                    .enumerate()
                                    .map(|(axis, name)| {
                                        Record::new(
                                            "P",
                                            vec![
                                                (*name).into(),
                                                "Number".into(),
                                                "".into(),
                                                "A".into(),
                                                first[axis].into(),
                                            ],
                                        )
                                    }),
                            ),
                        ),
                    );
                    count("AnimationCurveNode");
                    links.push(link(curve_node, layer));
                    links.push(Record::new(
                        "C",
                        vec![
                            "OP".into(),
                            curve_node.into(),
                            node_ids[node].into(),
                            property_name.into(),
                        ],
                    ));
                    let times: Vec<i64> = (keys.iter()).map(|(at, _)| ticks(*at)).collect();
                    for (axis, channel) in ["d|X", "d|Y", "d|Z"].iter().enumerate() {
                        let curve = id();
                        let values: Vec<f32> =
                            keys.iter().map(|(_, value)| value[axis] as f32).collect();
                        objects.push(
                            Record::new(
                                "AnimationCurve",
                                vec![curve.into(), object_name("", "AnimCurve").into(), "".into()],
                            )
                            .with(one("Default", f64::from(values[0])))
                            .with(one("KeyVer", 4009))
                            .with(Record::new("KeyTime", vec![Value::I64s(times.clone())]))
                            .with(Record::new("KeyValueFloat", vec![Value::F32s(values)]))
                            // Linear keys, as KOTOR's clips blend between
                            // their keys.
                            .with(Record::new("KeyAttrFlags", vec![Value::I32s(vec![LINEAR_KEYS])]))
                            .with(Record::new(
                                "KeyAttrDataFloat",
                                vec![Value::F32s(vec![0.0, 0.0, 0.0, 0.0])],
                            ))
                            .with(Record::new(
                                "KeyAttrRefCount",
                                vec![Value::I32s(vec![times.len() as i32])],
                            )),
                        );
                        count("AnimationCurve");
                        links.push(Record::new(
                            "C",
                            vec![
                                "OP".into(),
                                curve.into(),
                                curve_node.into(),
                                (*channel).into(),
                            ],
                        ));
                    }
                }
            }
        }
        let total: i32 = counts.values().sum::<i32>() + 1;
        let mut definitions = Record::new("Definitions", Vec::new())
            .with(one("Version", 100))
            .with(one("Count", total))
            .with(Record::new("ObjectType", vec!["GlobalSettings".into()]).with(one("Count", 1)));
        for (kind, count) in &counts {
            definitions = definitions
                .with(Record::new("ObjectType", vec![(*kind).into()]).with(one("Count", *count)));
        }

        let header = Record::new("FBXHeaderExtension", Vec::new())
            .with(one("FBXHeaderVersion", 1003))
            .with(one("FBXVersion", VERSION as i32))
            .with(one("EncryptionType", 0))
            .with(one("Creator", CREATOR));
        let axis = |name: &str, value: i32| setting(name, "int", "Integer", Value::I32(value));
        let scale = |name: &str| setting(name, "double", "Number", Value::F64(100.0));
        let global = Record::new("GlobalSettings", Vec::new())
            .with(one("Version", 1000))
            .with(Record::new("Properties70", Vec::new()).with_all([
                axis("UpAxis", 2),
                axis("UpAxisSign", 1),
                axis("FrontAxis", 1),
                axis("FrontAxisSign", -1),
                axis("CoordAxis", 0),
                axis("CoordAxisSign", 1),
                axis("OriginalUpAxis", 2),
                axis("OriginalUpAxisSign", 1),
                scale("UnitScaleFactor"),
                scale("OriginalUnitScaleFactor"),
                // 30 frames a second, as KOTOR keys its clips. Blender plays
                // and bakes the file at this rate, so each key of a clip
                // falls on a whole frame and none is lost.
                setting("TimeMode", "enum", "", Value::I32(TIME_MODE_30)),
                setting("CustomFrameRate", "double", "Number", Value::F64(30.0)),
            ]));
        let documents = Record::new("Documents", Vec::new())
            .with(one("Count", 1))
            .with(
                Record::new("Document", vec![id().into(), "".into(), "Scene".into()])
                    .with(Record::new("Properties70", Vec::new()))
                    .with(one("RootNode", 0i64)),
            );
        binary(&[
            header,
            one("FileId", Value::Raw(vec![0; 16])),
            one("CreationTime", "1970-01-01 10:00:00:000"),
            one("Creator", CREATOR),
            global,
            documents,
            Record::new("References", Vec::new()),
            definitions,
            Record::new("Objects", Vec::new()).with_all(objects),
            Record::new("Connections", Vec::new()).with_all(links),
        ])
    }
}

/// A mesh's geometry object: its vertices, its triangles (each third
/// corner's index written as `-(index + 1)`, as FBX ends a face), and its
/// layers: a normal for each vertex, one or two sets of texture places,
/// and one material for every face.
fn geometry_record(id: i64, name: &str, mesh: &Mesh) -> Record {
    let flat3 = |values: &[[f32; 3]]| -> Vec<f64> {
        values.iter().flat_map(|v| v.map(f64::from)).collect()
    };
    let flat2 = |values: &[[f32; 2]]| -> Vec<f64> {
        values.iter().flat_map(|v| v.map(f64::from)).collect()
    };
    let mut corners: Vec<i32> = Vec::with_capacity(mesh.triangles.len() * 3);
    for &[a, b, c] in &mesh.triangles {
        corners.extend([a as i32, b as i32, -(c as i32) - 1]);
    }
    // One normal for each vertex, as kjk's vertices have, so a program
    // that joins corners by their normal joins them as kjk had them.
    let normals: Vec<[f32; 3]> = (0..mesh.positions.len())
        .map(|vertex| mesh.normals.get(vertex).copied().unwrap_or([0.0, 0.0, 1.0]))
        .collect();
    let uv_indices: Vec<i32> = mesh
        .triangles
        .iter()
        .flat_map(|corner| corner.map(|vertex| vertex as i32))
        .collect();
    let uv_layer = |index: i32, set: &str, places: &[[f32; 2]]| {
        Record::new("LayerElementUV", vec![index.into()])
            .with(one("Version", 101))
            .with(one("Name", set))
            .with(one("MappingInformationType", "ByPolygonVertex"))
            .with(one("ReferenceInformationType", "IndexToDirect"))
            .with(Record::new("UV", vec![Value::F64s(flat2(places))]))
            .with(Record::new(
                "UVIndex",
                vec![Value::I32s(uv_indices.clone())],
            ))
    };
    let element = |kind: &str, index: i32| {
        Record::new("LayerElement", Vec::new())
            .with(one("Type", kind))
            .with(one("TypedIndex", index))
    };
    let mut record = Record::new(
        "Geometry",
        vec![
            id.into(),
            object_name(name, "Geometry").into(),
            "Mesh".into(),
        ],
    )
    .with(Record::new("Properties70", Vec::new()))
    .with(one("GeometryVersion", 124))
    .with(Record::new(
        "Vertices",
        vec![Value::F64s(flat3(&mesh.positions))],
    ))
    .with(Record::new(
        "PolygonVertexIndex",
        vec![Value::I32s(corners)],
    ))
    .with(
        Record::new("LayerElementNormal", vec![0.into()])
            .with(one("Version", 101))
            .with(one("Name", ""))
            .with(one("MappingInformationType", "ByVertice"))
            .with(one("ReferenceInformationType", "Direct"))
            .with(Record::new("Normals", vec![Value::F64s(flat3(&normals))])),
    )
    .with(uv_layer(0, "UVMap", &mesh.uv));
    let second = mesh.uv2.len() == mesh.positions.len() && !mesh.uv2.is_empty();
    if second {
        record = record.with(uv_layer(1, "LightMap", &mesh.uv2));
    }
    record = record
        .with(
            Record::new("LayerElementMaterial", vec![0.into()])
                .with(one("Version", 101))
                .with(one("Name", ""))
                .with(one("MappingInformationType", "AllSame"))
                .with(one("ReferenceInformationType", "IndexToDirect"))
                .with(Record::new("Materials", vec![Value::I32s(vec![0])])),
        )
        .with(
            Record::new("Layer", vec![0.into()])
                .with(one("Version", 100))
                .with(element("LayerElementNormal", 0))
                .with(element("LayerElementMaterial", 0))
                .with(element("LayerElementUV", 0)),
        );
    if second {
        record = record.with(
            Record::new("Layer", vec![1.into()])
                .with(one("Version", 100))
                .with(element("LayerElementUV", 1)),
        );
    }
    record
}

// What kjk exports.

/// A texture's first level as a PNG file's bytes, top row first. `bottom_up`
/// says that the texture keeps its bottom row first, as the games' TGA and
/// TPC textures do.
fn texture_png(texture: &TextureIr, bottom_up: bool) -> Result<Vec<u8>, String> {
    let decoded = texture.decoded();
    let first = decoded.mips.first().ok_or("the texture has no pixels")?;
    let mut image = image::RgbaImage::from_raw(decoded.width, decoded.height, first.clone())
        .ok_or("the texture's size does not match its pixels")?;
    if bottom_up {
        image::imageops::flip_vertical_in_place(&mut image);
    }
    crate::export::png(&image::DynamicImage::ImageRgba8(image))
}

/// A file name made of `name`: letters, digits, `-` and `_` kept, anything
/// else made `_`.
fn file_safe(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// A skinned mesh's weights as the FBX skin has them: for each bone (a node
/// of the model) the vertices it moves and how much. Empty for a mesh no
/// bone moves. `nodes` is the model's node count: a joint past it is
/// skipped.
fn skin_of(mesh: &asset_odyssey::model::MeshIr, nodes: usize) -> Vec<(usize, Vec<(u32, f32)>)> {
    let Some(skin) = &mesh.skin else {
        return Vec::new();
    };
    let mut by_bone: BTreeMap<usize, Vec<(u32, f32)>> = BTreeMap::new();
    for (vertex, (joints, weights)) in skin
        .vertex_joints
        .iter()
        .zip(&skin.vertex_weights)
        .enumerate()
    {
        for (&slot, &weight) in joints.iter().zip(weights) {
            if weight <= 0.0 {
                continue;
            }
            let Some(&bone) = skin
                .joints
                .get(usize::from(slot))
                .filter(|&&bone| bone < nodes)
            else {
                continue;
            };
            by_bone
                .entry(bone)
                .or_default()
                .push((vertex as u32, weight));
        }
    }
    by_bone.into_iter().collect()
}

/// `name` without an image or model file's ending (`.jpg`, `.tga`, `.png`,
/// `.dds`, `.glm` or `.md3`), as Jedi Academy names its textures and
/// models by their paths.
fn without_ending(name: &str) -> &str {
    let lower = name.to_ascii_lowercase();
    for ending in [".jpg", ".jpeg", ".tga", ".png", ".dds", ".glm", ".md3"] {
        if lower.ends_with(ending) {
            return &name[..name.len() - ending.len()];
        }
    }
    name
}

/// The FBX file's name for a model named `name`: the last part of its path
/// without its ending, or for a Jedi Academy player's `model.glm`, the
/// player's folder and `model` (`kyle_model`).
pub fn model_file(name: &str) -> String {
    let parts: Vec<&str> = without_ending(name)
        .split(['/', '\\'])
        .filter(|part| !part.is_empty())
        .collect();
    let stem = match parts.as_slice() {
        [.., folder, last] if last.eq_ignore_ascii_case("model") => format!("{folder}_{last}"),
        [.., last] => (*last).to_string(),
        [] => "model".to_string(),
    };
    format!("{}.fbx", file_safe(&stem))
}

/// The FBX file's name for the model project named `name`.
pub fn project_file(name: &str) -> String {
    format!("{}.fbx", file_safe(name))
}

/// A model of KOTOR 1 or KOTOR 2 as FBX, with its textures as PNG files:
/// each file's name and bytes, the FBX file first. The node tree is kept,
/// each node with its place and turn. `textures` holds the textures the
/// meshes name, by name, as the viewer read them. A texture not among them
/// is left out, and its material has no map.
pub fn game_files(
    model: &ModelIr,
    textures: &BTreeMap<String, TextureIr>,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    model_files(model, textures, (Rows::BottomFirst, &[], None))
}

/// `game_files`, with `takes` written into the FBX file as its animations
/// (`takes_of` makes them of a body's KOTOR clips), and `game`, the key of
/// the game the model is from (`k1` or `tsl`), on its own node (`GAME`).
pub fn game_files_with_takes(
    model: &ModelIr,
    textures: &BTreeMap<String, TextureIr>,
    (takes, game): (&[Take], &str),
) -> Result<Vec<(String, Vec<u8>)>, String> {
    model_files(model, textures, (Rows::BottomFirst, takes, Some(game)))
}

/// A model of Jedi Academy as FBX (a GLM in its base pose, or an MD3), as
/// `game_files` writes one, read as the viewer reads it
/// (`asset_ja::model`). A GLM's bones are left out: in the base pose they
/// hold no place of their own, so they would only stand empty at the
/// origin. Its surfaces are meshes under the model's node.
pub fn ja_files(
    model: &ModelIr,
    textures: &BTreeMap<String, TextureIr>,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut kept = model.clone();
    let used: std::collections::BTreeSet<usize> =
        model.meshes.iter().map(|mesh| mesh.node).collect();
    let keep: Vec<bool> = (0..model.nodes.len())
        .map(|node| node == 0 || used.contains(&node))
        .collect();
    // Each kept node's new number, its parent found among the kept.
    let mut number = vec![0usize; model.nodes.len()];
    kept.nodes.clear();
    for (at, node) in model.nodes.iter().enumerate() {
        if !keep[at] {
            continue;
        }
        let mut parent = node.parent;
        while let Some(up) = parent.filter(|&up| !keep[up]) {
            parent = model.nodes[up].parent;
        }
        number[at] = kept.nodes.len();
        kept.nodes.push(asset_odyssey::model::NodeIr {
            parent: parent.map(|up| number[up]),
            ..node.clone()
        });
    }
    for mesh in &mut kept.meshes {
        mesh.node = number[mesh.node];
        mesh.skinned = false;
        mesh.skin = None;
    }
    model_files(&kept, textures, (Rows::TopFirst, &[], None))
}

/// Which row of a game's texture comes first as the viewer keeps it: the
/// bottom row for the KOTOR games' TGA and TPC textures, whose texture
/// places count up from the bottom row, and the top row for Jedi Academy's,
/// whose places count down from the top row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rows {
    BottomFirst,
    TopFirst,
}

/// `model` as FBX, its textures kept with their rows as `rows` says.
fn model_files(
    model: &ModelIr,
    textures: &BTreeMap<String, TextureIr>,
    (rows, takes, game): (Rows, &[Take], Option<&str>),
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut scene = Scene {
        takes: takes.to_vec(),
        ..Scene::default()
    };
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut material_of: BTreeMap<String, usize> = BTreeMap::new();
    for node in &model.nodes {
        scene.nodes.push(Node {
            name: node.name.clone(),
            parent: node.parent,
            translation: node.translation,
            rotation: node.rotation,
            mesh: None,
            custom: Vec::new(),
            bone: false,
        });
    }
    for mesh in &model.meshes {
        if mesh.indices.is_empty() {
            continue;
        }
        let key = mesh
            .texture
            .clone()
            .unwrap_or_else(String::new)
            .to_ascii_lowercase();
        let material = match material_of.get(&key) {
            Some(&at) => at,
            None => {
                let mut maps = Vec::new();
                let named = mesh.texture.as_deref().unwrap_or("");
                if let Some(texture) = textures.get(named).or_else(|| textures.get(&key)) {
                    let file = format!("{}.png", file_safe(without_ending(&key)));
                    files.push((
                        file.clone(),
                        texture_png(texture, rows == Rows::BottomFirst)?,
                    ));
                    maps.push((Slot::Color, file));
                }
                scene.materials.push(Material {
                    name: if key.is_empty() {
                        "untextured".to_string()
                    } else {
                        key.clone()
                    },
                    color: mesh.diffuse,
                    maps,
                });
                material_of.insert(key, scene.materials.len() - 1);
                scene.materials.len() - 1
            }
        };
        let built = Mesh {
            positions: mesh.positions.clone(),
            normals: mesh.normals.clone(),
            // FBX counts texture places up from the image's bottom row.
            uv: match rows {
                Rows::BottomFirst => mesh.uv1.clone(),
                Rows::TopFirst => mesh.uv1.iter().map(|[u, v]| [*u, 1.0 - v]).collect(),
            },
            uv2: mesh.uv2.clone(),
            triangles: mesh.indices.as_chunks::<3>().0.to_vec(),
            material,
            skin: skin_of(mesh, model.nodes.len()),
        };
        // A node keeps its first mesh. Another mesh of the same node hangs
        // under it as a node of its own.
        let count = scene.nodes.len();
        let holder = &mut scene.nodes[mesh.node];
        if holder.mesh.is_none() {
            holder.mesh = Some(built);
            holder.custom = mesh_custom(mesh);
        } else {
            let name = format!("{}_{count}", holder.name);
            scene.nodes.push(Node {
                name,
                parent: Some(mesh.node),
                translation: [0.0; 3],
                rotation: [0.0, 0.0, 0.0, 1.0],
                mesh: Some(built),
                custom: mesh_custom(mesh),
                bone: false,
            });
        }
    }
    let root = animation_root_name(model);
    mark_skeleton(&mut scene, (model.supermodel.as_deref(), root.as_deref()));
    mark_animation_scale(&mut scene, model.animation_scale);
    if let (Some(node), Some(game)) = (scene.nodes.first_mut(), game) {
        node.custom
            .push((GAME.to_string(), Custom::Text(game.to_string())));
    }
    files.insert(0, (model_file(&model.name), scene.fbx()));
    Ok(files)
}

/// The model's own node of `scene` (the first) given the animation scale
/// `scale` (`ANIMATION_SCALE`), where it is a number above 0 other than 1.
fn mark_animation_scale(scene: &mut Scene, scale: f32) {
    if let Some(node) = scene.nodes.first_mut()
        && scale > 0.0
        && (scale - 1.0).abs() > 1e-6
    {
        node.custom.push((
            ANIMATION_SCALE.to_string(),
            Custom::Number(f64::from(scale)),
        ));
    }
}

/// The nodes of `scene` marked as a skeleton's. The nodes that move a
/// skinned mesh are bones, and so is each node above one, up to the
/// model's own node (the first). A node with no mesh, named as the games
/// name their hooks, is a hook. Any other empty node that is no bone is
/// marked as a node of its own, so a skeleton read back keeps it under its
/// bone. The model's own node names the `supermodel`, if there is one.
fn mark_skeleton(scene: &mut Scene, (supermodel, animation_root): (Option<&str>, Option<&str>)) {
    let mut bones = vec![false; scene.nodes.len()];
    for node in &scene.nodes {
        for &(bone, _) in node.mesh.iter().flat_map(|mesh| &mesh.skin) {
            let mut at = Some(bone);
            while let Some(index) = at.filter(|&index| index != 0 && !bones[index]) {
                bones[index] = true;
                at = scene.nodes[index].parent;
            }
        }
    }
    for (node, bone) in scene.nodes.iter_mut().zip(bones) {
        node.bone = bone && node.mesh.is_none();
    }
    for node in scene.nodes.iter_mut().skip(1) {
        if node.mesh.is_some() || node.bone {
            continue;
        }
        let role = if node.name.to_ascii_lowercase().ends_with("hook") {
            HOOK_ROLE
        } else {
            NODE_ROLE
        };
        node.custom = vec![(ROLE.to_string(), Custom::Text(role.to_string()))];
    }
    if let (Some(root), Some(supermodel)) = (scene.nodes.first_mut(), supermodel) {
        root.custom
            .push((SUPERMODEL.to_string(), Custom::Text(supermodel.to_string())));
    }
    if let (Some(root), Some(animation_root)) = (scene.nodes.first_mut(), animation_root) {
        root.custom.push((
            ANIMATION_ROOT.to_string(),
            Custom::Text(animation_root.to_string()),
        ));
    }
}

/// A model project as FBX, with its textures and maps as PNG files: each
/// file's name and bytes, the FBX file first. The model is as the viewer
/// shows it: its adjustment (scale, turn and origin) is in its vertices,
/// so in Blender it stands at the origin the game holds it by. Its meshes
/// hang under one node named after the project, and each hook is an empty
/// object under it, at its point.
pub fn project_files(project: &ModelProject) -> Result<Vec<(String, Vec<u8>)>, String> {
    project_files_with(project, None)
}

/// A skeleton a model project's meshes are bound to (`crate::rig`), for
/// `project_files_with`.
#[derive(Debug, Clone, Default)]
pub struct Rig {
    /// The skeleton's nodes under the project's node: each with its name,
    /// its parent (an index into this list, before it; none for a node
    /// under the project's node), and its place and turn (x y z w) in its
    /// parent's space at rest.
    pub nodes: Vec<RigNode>,
    /// The supermodel the skeleton's clips come from.
    pub supermodel: Option<String>,
    /// The node from which down the clips' keys are taken
    /// (`ANIMATION_ROOT`).
    pub animation_root: Option<String>,
    /// The animation scale of the game's body the skeleton comes from
    /// (`ANIMATION_SCALE`): 1.06 for K1's Sith trooper. The game multiplies
    /// each clip's place keys by it. A scale of 0, as `Rig::default()` has
    /// it, counts as 1.
    pub animation_scale: f32,
    /// The body's own clips, as animations of the file (`takes_of`): a
    /// body's mesh edits, saved as its new source, keep the clips it had.
    pub takes: Vec<Take>,
    /// For each mesh of the project's source, in order: its vertices and
    /// normals in the project's space, and the bones that move them, each
    /// an index into `nodes` with its vertices and their weights.
    pub meshes: Vec<RigMesh>,
}

/// A node of a `Rig`: its name, its parent, and its place and turn.
pub type RigNode = (String, Option<usize>, [f32; 3], [f32; 4]);

/// A mesh of a `Rig`: its vertices and normals, and its skin.
#[derive(Debug, Clone, Default)]
pub struct RigMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub skin: Vec<(usize, Vec<(u32, f32)>)>,
    /// The triangles of the mesh that are kept, where a cut keeps only some
    /// (`rig::cut_at_neck`). None keeps them all. A vertex no kept triangle
    /// uses is left out.
    pub triangles: Option<Vec<[u32; 3]>>,
    /// The vertices a cut made, after the mesh's own in `positions`: each
    /// between two vertices of the mesh, that share of the way. Its texture
    /// places are blended from theirs.
    pub added: Vec<(u32, u32, f32)>,
}

/// `mesh` with only `triangles`, and only the vertices they use, numbered
/// again in their order.
fn kept_part(mesh: Mesh, triangles: &[[u32; 3]]) -> Mesh {
    let mut number: Vec<Option<u32>> = vec![None; mesh.positions.len()];
    let mut order: Vec<usize> = Vec::new();
    for &corner in triangles.iter().flatten() {
        let corner = corner as usize;
        if corner < number.len() && number[corner].is_none() {
            number[corner] = Some(order.len() as u32);
            order.push(corner);
        }
    }
    let pick = |values: &[[f32; 3]]| -> Vec<[f32; 3]> {
        order
            .iter()
            .filter_map(|&at| values.get(at).copied())
            .collect()
    };
    let pick2 = |values: &[[f32; 2]]| -> Vec<[f32; 2]> {
        order
            .iter()
            .filter_map(|&at| values.get(at).copied())
            .collect()
    };
    Mesh {
        positions: pick(&mesh.positions),
        normals: pick(&mesh.normals),
        uv: pick2(&mesh.uv),
        uv2: pick2(&mesh.uv2),
        triangles: (triangles.iter())
            .filter_map(|corners| {
                let [a, b, c] =
                    corners.map(|corner| number.get(corner as usize).copied().flatten());
                Some([a?, b?, c?])
            })
            .collect(),
        material: mesh.material,
        skin: (mesh.skin.into_iter())
            .map(|(bone, moved)| {
                let moved = (moved.into_iter())
                    .filter_map(|(vertex, weight)| {
                        Some((number.get(vertex as usize).copied().flatten()?, weight))
                    })
                    .collect::<Vec<_>>();
                (bone, moved)
            })
            .filter(|(_, moved)| !moved.is_empty())
            .collect(),
    }
}

/// A model project as FBX, as `project_files` writes it. With a `rig`, the
/// meshes stand where the rig places them, bound to its skeleton, which
/// hangs under the project's node, and the project's own hooks are left
/// out: the skeleton brings its own.
pub fn project_files_with(
    project: &ModelProject,
    rig: Option<&Rig>,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let source = project.source_path();
    let imported = crate::import(&source)?;
    let model = &imported.model;
    let adjust = &project.adjust;
    let mut scene = Scene::default();
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    scene.nodes.push(Node {
        name: project.name.clone(),
        parent: None,
        translation: [0.0; 3],
        rotation: [0.0, 0.0, 0.0, 1.0],
        mesh: None,
        custom: Vec::new(),
        bone: false,
    });
    for (name, parent, translation, rotation) in rig.iter().flat_map(|rig| &rig.nodes) {
        scene.nodes.push(Node {
            name: name.clone(),
            parent: Some(parent.map_or(0, |parent| parent + 1)),
            translation: *translation,
            rotation: *rotation,
            mesh: None,
            custom: Vec::new(),
            bone: false,
        });
    }
    let maps = crate::map_images(&source)?;
    let mut material_of: BTreeMap<String, usize> = BTreeMap::new();
    for (number, mesh) in model.meshes.iter().enumerate() {
        let key = mesh.texture.clone().unwrap_or_else(String::new);
        let material = match material_of.get(&key) {
            Some(&at) => at,
            None => {
                let facts = (imported.materials.iter())
                    .find(|material| material.drawn.as_deref() == Some(key.as_str()));
                let stem = file_safe(key.strip_prefix(crate::TEXTURE_PREFIX).unwrap_or(&key));
                let mut slots = Vec::new();
                let plain = format!("{}{}", crate::TEXTURE_PREFIX, crate::PLAIN_TEXTURE);
                if let Some(texture) = imported.textures.get(&key).filter(|_| key != plain) {
                    let file = format!("{stem}.png");
                    files.push((file.clone(), texture_png(texture, false)?));
                    slots.push((Slot::Color, file));
                }
                for map in maps
                    .iter()
                    .filter(|map| facts.is_some_and(|facts| facts.name == map.material))
                {
                    let Some(slot) = Slot::of(map.kind).filter(|slot| *slot != Slot::Color) else {
                        continue;
                    };
                    let suffix = match slot {
                        Slot::Normal => "normal",
                        Slot::Metallic => "metallic",
                        _ => "roughness",
                    };
                    let file = format!("{stem}_{suffix}.png");
                    if slots.iter().any(|(_, known)| *known == file) {
                        continue;
                    }
                    let image = image::load_from_memory(&map.bytes)
                        .map_err(|error| format!("{}: {error}", map.property))?;
                    files.push((file.clone(), crate::export::png(&image)?));
                    slots.push((slot, file));
                }
                scene.materials.push(Material {
                    name: facts.map_or_else(|| "material".to_string(), |facts| facts.name.clone()),
                    color: [1.0; 3],
                    maps: slots,
                });
                material_of.insert(key, scene.materials.len() - 1);
                scene.materials.len() - 1
            }
        };
        let world = model.nodes.get(mesh.node).map(|node| node.world);
        let rigged = rig.and_then(|rig| rig.meshes.get(number));
        let built = Mesh {
            positions: (mesh.positions.iter())
                .map(|point| {
                    let point = world
                        .as_ref()
                        .map_or(*point, |world| crate::export::through(world, *point));
                    adjust.apply(point)
                })
                .collect(),
            normals: (mesh.normals.iter())
                .map(|normal| {
                    let normal = (world.as_ref()).map_or(*normal, |world| {
                        crate::export::through_direction(world, *normal)
                    });
                    crate::export::unit(adjust.turned(normal))
                })
                .collect(),
            // The import counted texture places down from the top row; FBX
            // counts them up from the bottom row.
            uv: mesh.uv1.iter().map(|[u, v]| [*u, 1.0 - v]).collect(),
            uv2: Vec::new(),
            triangles: mesh.indices.as_chunks::<3>().0.to_vec(),
            material,
            skin: Vec::new(),
        };
        let built = match rigged {
            Some(rigged) => {
                let blend = |values: &[[f32; 2]]| -> Vec<[f32; 2]> {
                    let mut values = values.to_vec();
                    if values.is_empty() {
                        return values;
                    }
                    for &(from, to, share) in &rigged.added {
                        let [a, b] = [from, to]
                            .map(|at| values.get(at as usize).copied().unwrap_or([0.0; 2]));
                        values.push([a[0] + (b[0] - a[0]) * share, a[1] + (b[1] - a[1]) * share]);
                    }
                    values
                };
                let built = Mesh {
                    uv: blend(&built.uv),
                    uv2: blend(&built.uv2),
                    positions: rigged.positions.clone(),
                    normals: rigged.normals.clone(),
                    skin: (rigged.skin.iter())
                        .map(|(bone, moved)| (bone + 1, moved.clone()))
                        .collect(),
                    ..built
                };
                match &rigged.triangles {
                    Some(triangles) => kept_part(built, triangles),
                    None => built,
                }
            }
            None => built,
        };
        if built.triangles.is_empty() {
            continue;
        }
        scene.nodes.push(Node {
            name: format!("{}_mesh{number}", project.name),
            parent: Some(0),
            translation: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            mesh: Some(built),
            custom: mesh_custom(mesh),
            bone: false,
        });
    }
    if let Some(rig) = rig.filter(|rig| !rig.nodes.is_empty()) {
        mark_skeleton(
            &mut scene,
            (rig.supermodel.as_deref(), rig.animation_root.as_deref()),
        );
        mark_animation_scale(&mut scene, rig.animation_scale);
        scene.takes = rig.takes.clone();
        files.insert(0, (project_file(&project.name), scene.fbx()));
        return Ok(files);
    }
    for (name, point) in &project.hooks {
        scene.nodes.push(Node {
            name: name.clone(),
            parent: Some(0),
            translation: adjust.apply(*point),
            rotation: [0.0, 0.0, 0.0, 1.0],
            mesh: None,
            custom: vec![(ROLE.to_string(), Custom::Text(HOOK_ROLE.to_string()))],
            bone: false,
        });
    }
    files.insert(0, (project_file(&project.name), scene.fbx()));
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Jedi Academy model written as FBX keeps its root and its mesh, not
    /// the bones that hold no place in the base pose, and its texture
    /// places are counted up from the bottom row: JA's (0.25, 0) is FBX's
    /// (0.25, 1), which kjk's import reads as (0.25, 0) again.
    #[test]
    fn ja_models_lose_their_empty_bones() {
        use asset_odyssey::model::{IDENTITY, MeshIr, NodeIr};
        let node = |name: &str, parent: Option<usize>| NodeIr {
            name: name.to_string(),
            parent,
            translation: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            world: IDENTITY,
            animated: parent.is_some(),
        };
        let model = ModelIr {
            name: "models/weapons2/test/test_w.glm".to_string(),
            supermodel: None,
            nodes: vec![
                node("test_w", None),
                node("model_root", Some(0)),
                node("bone", Some(1)),
            ],
            meshes: vec![MeshIr {
                node: 0,
                positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
                normals: vec![[0.0, 0.0, 1.0]; 3],
                uv1: vec![[0.25, 0.0], [1.0, 0.0], [0.0, 1.0]],
                uv2: Vec::new(),
                indices: vec![0, 1, 2],
                texture: None,
                lightmap: None,
                transparency_hint: 0,
                skinned: true,
                shadow: false,
                self_illum: [0.0; 3],
                alpha: 1.0,
                ambient: [1.0; 3],
                diffuse: [1.0; 3],
                uv_scroll: None,
                skin: None,
                dangly: None,
                referenced: false,
            }],
            lights: Vec::new(),
            emitters: Vec::new(),
            animations: Vec::new(),
            animation_scale: 1.0,
            affected_by_fog: false,
            refusals: Vec::new(),
            folded: Vec::new(),
        };
        let files = ja_files(&model, &BTreeMap::new()).unwrap();
        assert_eq!(files[0].0, "test_w.fbx");
        let fbx = &files[0].1;
        let has = |name: &str| {
            fbx.windows(name.len())
                .any(|bytes| bytes == name.as_bytes())
        };
        assert!(has("test_w\u{0}\u{1}Model"));
        assert!(!has("bone\u{0}\u{1}Model"), "the empty bone is left out");
        let folder = std::env::temp_dir().join(format!("kjk-fbx-ja-{}", std::process::id()));
        crate::export::write(&folder, &files).unwrap();
        let read = crate::import(&folder.join("test_w.fbx")).unwrap();
        let mesh = &read.model.meshes[0];
        let corner = (mesh.positions.iter().zip(&mesh.uv1))
            .find(|(point, _)| point[0] < 0.5 && point[1] < 0.5)
            .map(|(_, uv)| *uv);
        assert_eq!(corner, Some([0.25, 0.0]));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn turns_become_degrees() {
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let near = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4);
        assert!(near(euler_degrees([0.0, 0.0, 0.0, 1.0]), [0.0; 3]));
        assert!(near(
            euler_degrees([0.0, 0.0, half, half]),
            [0.0, 0.0, 90.0]
        ));
        assert!(near(
            euler_degrees([half, 0.0, 0.0, half]),
            [90.0, 0.0, 0.0]
        ));
        assert!(near(
            euler_degrees([0.0, half, 0.0, half]),
            [0.0, 90.0, 0.0]
        ));
    }

    /// A take written into an FBX file reads back as an animation stack of
    /// its name and length, and moves its node as its keys say. A bone 1 m
    /// up under the root is keyed at 0 s at rest, and at 1 s 0.5 m higher and
    /// turned a quarter about Z. Read back with ufbx at 0.5 s, it stands
    /// halfway, at 1.25 m, turned an eighth (45°) about Z.
    #[test]
    fn takes_read_back_as_animation() {
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let node = |name: &str, parent: Option<usize>, translation: [f32; 3]| Node {
            name: name.to_string(),
            parent,
            translation,
            rotation: [0.0, 0.0, 0.0, 1.0],
            mesh: None,
            custom: Vec::new(),
            bone: parent.is_some(),
        };
        let scene = Scene {
            nodes: vec![
                node("root", None, [0.0; 3]),
                node("bone", Some(0), [0.0, 0.0, 1.0]),
            ],
            materials: Vec::new(),
            takes: vec![Take {
                name: "lift".to_string(),
                length: 1.0,
                tracks: vec![TakeTrack {
                    node: "bone".to_string(),
                    places: vec![(0.0, [0.0, 0.0, 1.0]), (1.0, [0.0, 0.0, 1.5])],
                    turns: vec![(0.0, [0.0, 0.0, 0.0, 1.0]), (1.0, [0.0, 0.0, half, half])],
                }],
            }],
        };
        let bytes = scene.fbx();
        let read = ufbx::load_memory(&bytes, ufbx::LoadOpts::default()).expect("the file reads");
        assert_eq!(read.anim_stacks.len(), 1);
        let stack = &read.anim_stacks[0];
        assert_eq!(stack.element.name.as_ref(), "lift");
        assert!((stack.time_end - stack.time_begin - 1.0).abs() < 1e-4);
        let bone = read.find_node("bone").expect("the bone is there");
        let at = ufbx::evaluate_transform(&stack.anim, bone, 0.5);
        assert!(
            (at.translation.z - 1.25).abs() < 1e-3,
            "{}",
            at.translation.z
        );
        let turn = 2.0 * at.rotation.z.atan2(at.rotation.w);
        assert!(
            (turn.to_degrees() - 45.0).abs() < 0.5,
            "{}",
            turn.to_degrees()
        );
    }

    /// A take read back by kjk's own import (`crate::import`) is a clip of
    /// the bone it moves. The take is `takes_read_back_as_animation`'s, under
    /// a bone `hip` turned a quarter about X at rest, so a wrong space
    /// shows. At 1 s the bone's place is 0.5 m off its rest place along its
    /// parent's Z, and its turn is a quarter about Z. The take comes twice,
    /// as Blender writes an action: once for the triangle's object, which
    /// moves no bone, and once for the armature. The armature's is read,
    /// with no note. A third take, `Lift`, differs only in its capital, and
    /// reads as the same clip with a note that says so.
    #[test]
    fn takes_read_back_as_clips() {
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let node =
            |name: &str, parent: Option<usize>, translation: [f32; 3], rotation: [f32; 4]| Node {
                name: name.to_string(),
                parent,
                translation,
                rotation,
                mesh: None,
                custom: Vec::new(),
                bone: parent.is_some(),
            };
        let scene = Scene {
            nodes: vec![
                node("root", None, [0.0; 3], [0.0, 0.0, 0.0, 1.0]),
                node("hip", Some(0), [0.0, 0.0, 1.0], [half, 0.0, 0.0, half]),
                node("bone", Some(1), [0.0, 0.0, 0.5], [0.0, 0.0, 0.0, 1.0]),
                // A triangle the bone moves, so the file is a body.
                Node {
                    mesh: Some(Mesh {
                        positions: vec![[0.0, 0.0, 1.5], [0.1, 0.0, 1.5], [0.0, 0.1, 1.5]],
                        normals: vec![[0.0, 0.0, 1.0]; 3],
                        uv: vec![[0.0, 0.0]; 3],
                        uv2: Vec::new(),
                        triangles: vec![[0, 1, 2]],
                        material: 0,
                        skin: vec![(2, vec![(0, 1.0), (1, 1.0), (2, 1.0)])],
                    }),
                    ..node("skin", Some(0), [0.0; 3], [0.0, 0.0, 0.0, 1.0])
                },
            ],
            materials: vec![Material {
                name: "skin".to_string(),
                color: [1.0; 3],
                maps: Vec::new(),
            }],
            takes: vec![
                Take {
                    name: "skin|lift".to_string(),
                    length: 1.0,
                    tracks: vec![TakeTrack {
                        node: "skin".to_string(),
                        places: vec![(0.0, [0.0; 3]), (1.0, [0.0; 3])],
                        turns: Vec::new(),
                    }],
                },
                Take {
                    name: "Armature|lift".to_string(),
                    length: 1.0,
                    tracks: vec![TakeTrack {
                        node: "bone".to_string(),
                        places: vec![(0.0, [0.0, 0.0, 0.5]), (1.0, [0.0, 0.0, 1.0])],
                        turns: vec![(0.0, [0.0, 0.0, 0.0, 1.0]), (1.0, [0.0, 0.0, half, half])],
                    }],
                },
                Take {
                    name: "Armature|Lift".to_string(),
                    length: 1.0,
                    tracks: vec![TakeTrack {
                        node: "skin".to_string(),
                        places: vec![(0.0, [0.0; 3]), (1.0, [0.0; 3])],
                        turns: Vec::new(),
                    }],
                },
            ],
        };
        let path = std::env::temp_dir().join(format!("kjk-takes-{}.fbx", std::process::id()));
        std::fs::write(&path, scene.fbx()).unwrap();
        let imported = crate::import(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        let names: Vec<&str> = (imported.model.animations.iter())
            .map(|clip| clip.name.as_str())
            .collect();
        assert_eq!(names, ["lift"]);
        assert_eq!(
            imported.source.notes.len(),
            1,
            "{:?}",
            imported.source.notes
        );
        assert!(imported.source.notes[0].contains("lift and Lift"));
        let clip = &imported.model.animations[0];
        assert!((clip.length - 1.0).abs() < 1e-3);
        let track = (clip.tracks.iter())
            .find(|track| track.node == "bone")
            .expect("the bone is keyed");
        let (at, place) = *track.positions.last().unwrap();
        assert!((at - 1.0).abs() < 1e-3);
        assert!(
            place[0].abs() < 1e-3 && place[1].abs() < 1e-3 && (place[2] - 0.5).abs() < 1e-3,
            "{place:?}"
        );
        let (_, turn) = *track.orientations.last().unwrap();
        assert!(
            (turn[2] - half).abs() < 1e-3 && (turn[3] - half).abs() < 1e-3,
            "{turn:?}"
        );
    }
}
