//! Models made in other programs, brought into kjk's own model description
//! (`asset_odyssey::model::ModelIr`), so the level editor's model viewer
//! can draw them beside the games' models (`docs/LEVEL-EDIT.md`, "The
//! model viewer").
//!
//! `import` reads an FBX file with ufbx (`ufbx` crate, MIT or public
//! domain). ufbx converts every file into the space the KOTOR games use:
//! meters, Z up, right-handed. The front of an FBX model then faces −Y.
//! Each node's transform is baked into its mesh's vertices, so the model
//! has one root node and its meshes are in the model's own space. A mesh
//! with several materials becomes one mesh for each material. Every face
//! is split into triangles.
//!
//! Only the base color texture is drawn. kjk draws the games' look, which
//! has no normal, roughness or metallic maps. The model's other maps are
//! listed in `Imported::materials`, so they can be kept for later.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

pub mod blender;
pub mod export;
pub mod fbx;
pub mod project;
pub mod rig;

use asset_odyssey::model::{IDENTITY, MeshIr, ModelIr, NodeIr};
use asset_odyssey::texture::{Encoding, TextureFacts, TextureIr};

/// What a texture key of an imported model starts with, so it never names
/// a game's texture.
pub const TEXTURE_PREFIX: &str = "import:";
/// The name of the plain light grey texture a mesh without one is drawn
/// with, after `TEXTURE_PREFIX`.
pub const PLAIN_TEXTURE: &str = "plain";

/// A model read from a file of another program.
pub struct Imported {
    /// The model in kjk's description: meters, Z up.
    pub model: ModelIr,
    /// The base color textures the meshes name, by their keys.
    pub textures: BTreeMap<String, TextureIr>,
    pub source: Source,
    pub materials: Vec<MaterialFacts>,
    /// Texture files a material names that could not be found or read,
    /// each with the reason.
    pub missing: Vec<String>,
    /// The files on disk of every map the materials name (color, normal,
    /// roughness, metallic and others), beside the model or where it named
    /// them, each once. A map inside the model's file is not among them.
    pub texture_files: Vec<PathBuf>,
    /// The hooks the file marks (`fbx::ROLE`), each with its name and its
    /// point in the model's space, as kjk's own FBX export writes them.
    pub hooks: Vec<(String, [f32; 3])>,
    /// The supermodel kjk's FBX export named on a KOTOR model's node
    /// (`fbx::SUPERMODEL`), which a body rigged on it keeps.
    pub supermodel: Option<String>,
    /// The animation root kjk's FBX export named on a KOTOR model's node
    /// (`fbx::ANIMATION_ROOT`). The model's nodes are animated from it
    /// down, and no others.
    pub animation_root: Option<String>,
    /// The game kjk's FBX export named on a KOTOR model's node
    /// (`fbx::GAME`), by its key (`k1` or `tsl`).
    pub game: Option<String>,
}

/// What the file says about itself.
#[derive(Debug, Clone)]
pub struct Source {
    pub file: PathBuf,
    /// The program that wrote the file, as the file names it.
    pub creator: String,
    /// The length of the file's unit in meters (0.01 for centimeters), and
    /// its up axis, before ufbx converted them.
    pub unit_meters: f64,
    pub up: &'static str,
    /// What the import left out of the file or changed, each said for the
    /// creator, such as two actions read as one clip (`read_clips`).
    pub notes: Vec<String>,
}

/// One material of the model, with every texture map it names.
#[derive(Debug, Clone)]
pub struct MaterialFacts {
    pub name: String,
    /// Each map: the material's property that names it, as the file has
    /// it ("DiffuseColor", "NormalMap", "ShininessExponent", …), and the
    /// texture's file name.
    pub maps: Vec<(String, String)>,
    /// The key of the texture drawn as its base color, if it has one that
    /// reads.
    pub drawn: Option<String>,
}

/// Reads the FBX file at `path` (or an OBJ file, which ufbx also reads).
pub fn import(path: &Path) -> Result<Imported, String> {
    let shown = path.display();
    let name = path
        .to_str()
        .ok_or(format!("{shown}: the path is not text"))?;
    let opts = ufbx::LoadOpts {
        target_axes: ufbx::CoordinateAxes::right_handed_z_up(),
        target_unit_meters: 1.0,
        space_conversion: ufbx::SpaceConversion::ModifyGeometry,
        generate_missing_normals: true,
        ..Default::default()
    };
    let scene = ufbx::load_file(name, opts)
        .map_err(|error| format!("{shown}: {}", error.description.as_ref() as &str))?;
    let folder = path.parent().unwrap_or(Path::new("."));

    // Each material's maps, and its base color texture read.
    let mut textures = BTreeMap::new();
    let mut missing = Vec::new();
    let mut texture_files = Vec::new();
    let mut materials = Vec::new();
    let mut drawn_by_material: HashMap<u32, Option<String>> = HashMap::new();
    for material in scene.materials.iter() {
        let maps = (material.textures.iter())
            .map(|map| {
                let property: &str = map.material_prop.as_ref();
                (property.to_string(), file_name(&map.texture))
            })
            .collect();
        let base = (material.pbr.base_color.texture.as_ref()).or(material
            .fbx
            .diffuse_color
            .texture
            .as_ref());
        let drawn = base.and_then(|texture| {
            let key = format!("{TEXTURE_PREFIX}{}", file_stem(texture));
            if textures.contains_key(&key) {
                return Some(key);
            }
            match read_texture(texture, folder) {
                Ok((read, file)) => {
                    textures.insert(key.clone(), read);
                    texture_files.extend(file);
                    Some(key)
                }
                Err(why) => {
                    missing.push(format!("{}: {why}", file_name(texture)));
                    None
                }
            }
        });
        drawn_by_material.insert(material.element.typed_id, drawn.clone());
        // Every other map's file found on disk, so a project keeps a copy
        // of it for its export (`export::files`).
        for map in material.textures.iter() {
            if let Some(file) = texture_file(&map.texture, folder)
                && !texture_files.contains(&file)
            {
                texture_files.push(file);
            }
        }
        let name: &str = material.element.name.as_ref();
        materials.push(MaterialFacts {
            name: name.to_string(),
            maps,
            drawn,
        });
    }

    // The skeleton: each bone of the file, each node a skin binds, each
    // empty object under one of them (a hook, a weapon node such as
    // `rhand`, a dummy), and each empty object kjk's export marked in a
    // file with a skeleton, after the model's own node, each under the
    // nearest of them above it. A bone Blender adds at the end of a chain (named
    // `_end`) moves nothing and is left out.
    //
    // Each bone stands where the skin binds it (its bind pose), not where
    // the file's scene puts it: Blender writes its bones as they are posed
    // at the frame it exports from, and only the skin keeps their rest. A
    // node with no bind keeps its place under its parent as the file has it.
    let mut skeleton: Vec<(u32, NodeIr)> = Vec::new();
    let mut worlds: Vec<ufbx::Matrix> = vec![identity_matrix()];
    let mut file_worlds: Vec<ufbx::Matrix> = vec![identity_matrix()];
    let mut bind_worlds: HashMap<u32, ufbx::Matrix> = HashMap::new();
    for pose in scene.poses.iter().filter(|pose| pose.is_bind_pose) {
        for bone in pose.bone_poses.iter() {
            bind_worlds.insert(bone.bone_node.element.typed_id, bone.bone_to_world);
        }
    }
    for cluster in scene.skin_clusters.iter() {
        if let Some(bone) = cluster.bone_node.as_ref() {
            bind_worlds.insert(bone.element.typed_id, cluster.bind_to_world);
        }
    }
    let binds: std::collections::HashSet<u32> = (scene.skin_clusters.iter())
        .filter_map(|cluster| cluster.bone_node.as_ref().map(|bone| bone.element.typed_id))
        .collect();
    let has_skeleton = !binds.is_empty() || scene.nodes.iter().any(|node| node.bone.is_some());
    for node in scene.nodes.iter() {
        let name: &str = node.element.name.as_ref();
        let is_bone = node.bone.is_some() || binds.contains(&node.element.typed_id);
        if node.is_root
            || node.mesh.is_some()
            || (is_bone && name.to_ascii_lowercase().ends_with("_end"))
        {
            continue;
        }
        // The nearest node above it in the skeleton, else the model's node.
        let (mut parent, mut under) = (0, false);
        let mut above = node.parent.as_ref();
        while let Some(up) = above {
            if let Some(at) = skeleton
                .iter()
                .position(|(id, _)| *id == up.element.typed_id)
            {
                (parent, under) = (at + 1, true);
                break;
            }
            above = up.parent.as_ref();
        }
        // An empty object outside every skeleton is no part of a body,
        // unless kjk's export marked it as a node of a body that has a
        // skeleton (a hook or a dummy hanging from the model's own node,
        // such as `headconjure`).
        let marked = node
            .element
            .props
            .find_prop(fbx::ROLE)
            .is_some_and(|prop| !prop.value_str.as_ref().is_empty());
        if !is_bone && !under && !(marked && has_skeleton) {
            continue;
        }
        // Without its scale: Blender's FBX export scales an armature 100
        // times (its centimeters), which would shrink every bone's place in
        // its parent. The places stay in meters, as the model's are.
        let file_world = without_scale(&node.node_to_world);
        let world = match bind_worlds.get(&node.element.typed_id) {
            Some(bind) => without_scale(bind),
            None => ufbx::matrix_mul(
                &worlds[parent],
                &ufbx::matrix_mul(&ufbx::matrix_invert(&file_worlds[parent]), &file_world),
            ),
        };
        let local = ufbx::matrix_to_transform(&ufbx::matrix_mul(
            &ufbx::matrix_invert(&worlds[parent]),
            &world,
        ));
        let (t, q) = (local.translation, local.rotation);
        skeleton.push((
            node.element.typed_id,
            NodeIr {
                name: name.to_string(),
                parent: Some(parent),
                translation: [t.x as f32, t.y as f32, t.z as f32],
                rotation: [q.x as f32, q.y as f32, q.z as f32, q.w as f32],
                world: rows(&world),
                animated: is_bone,
            },
        ));
        worlds.push(world);
        file_worlds.push(file_world);
    }
    let bone_of = |id: u32| {
        skeleton
            .iter()
            .position(|(bone, _)| *bone == id)
            .map(|at| at + 1)
    };

    let mut meshes = Vec::new();
    let mut hooks = Vec::new();
    for node in scene.nodes.iter() {
        let props = &node.element.props;
        let text = |name: &str| {
            props
                .find_prop(name)
                .map(|prop| prop.value_str.as_ref().to_string())
        };
        let Some(mesh) = node.mesh.as_ref() else {
            if text(fbx::ROLE).as_deref() == Some(fbx::HOOK_ROLE) {
                let place =
                    bone_of(node.element.typed_id).map_or(&node.node_to_world, |at| &worlds[at]);
                let name: &str = node.element.name.as_ref();
                hooks.push((
                    name.to_string(),
                    [place.m03 as f32, place.m13 as f32, place.m23 as f32],
                ));
            }
            continue;
        };
        let to_world = node.geometry_to_world;
        let normals_to_world = ufbx::matrix_for_normals(&to_world);
        for part in mesh.material_parts.iter() {
            let texture = (mesh.materials.get(part.index as usize))
                .and_then(|material| drawn_by_material.get(&material.element.typed_id))
                .cloned()
                .flatten();
            // The skin's clusters as the mesh's joints: each cluster's bone
            // node, and its bind (the bone's place, inverted, as the
            // vertices are in the model's space).
            let skin = mesh.skin_deformers.first().map(|skin| {
                let joints: Vec<Option<usize>> = (skin.clusters.iter())
                    .map(|cluster| {
                        cluster
                            .bone_node
                            .as_ref()
                            .and_then(|bone| bone_of(bone.element.typed_id))
                    })
                    .collect();
                (skin.as_ref(), joints)
            });
            let mut built = part_mesh(
                mesh,
                part,
                (&to_world, &normals_to_world),
                texture,
                skin.as_ref()
                    .map(|(skin, joints)| (*skin, joints.as_slice())),
            );
            if let Some(found) = &mut built.skin {
                found.inverse_binds = (found.joints.iter())
                    .map(|&joint| rows(&ufbx::matrix_invert(&worlds[joint])))
                    .collect();
                found.rest_inverse_binds = found.inverse_binds.clone();
            }
            // A KOTOR mesh's own settings, where kjk's FBX export wrote
            // them (`fbx::mesh_custom`).
            if let Some(color) = text(fbx::SELF_ILLUM) {
                let parts: Vec<f32> = color
                    .split_whitespace()
                    .filter_map(|part| part.parse().ok())
                    .collect();
                if let [r, g, b] = parts[..] {
                    built.self_illum = [r, g, b];
                }
            }
            if let Some(prop) = props.find_prop(fbx::TRANSPARENCY_HINT) {
                built.transparency_hint = u32::try_from(prop.value_int).unwrap_or(0);
            }
            if let Some(prop) = props.find_prop(fbx::SHADOW) {
                built.shadow = prop.value_int != 0;
            }
            if let Some(prop) = props.find_prop(fbx::ALPHA) {
                built.alpha = prop.value_vec4.x as f32;
            }
            if !built.indices.is_empty() {
                meshes.push(built);
            }
        }
    }
    if meshes.is_empty() {
        return Err(format!("{shown}: no mesh with faces"));
    }
    // A mesh with no texture, because its material names none or its file
    // was not found, is drawn with a plain light grey one. The game draws no
    // mesh whose texture did not load (`kjk_game::material::mesh_drawn`), so
    // without it the model would not show at all. `missing` still names a
    // file that was not found.
    if meshes.iter().any(|mesh| mesh.texture.is_none()) {
        let key = format!("{TEXTURE_PREFIX}{PLAIN_TEXTURE}");
        textures.insert(
            key.clone(),
            TextureIr {
                width: 1,
                height: 1,
                encoding: Encoding::Rgba8,
                mips: vec![vec![200, 200, 200, 255]],
                cube: false,
                frames: 1,
                facts: TextureFacts::default(),
                faces: Vec::new(),
                frame_mips: Vec::new(),
            },
        );
        for mesh in meshes.iter_mut().filter(|mesh| mesh.texture.is_none()) {
            mesh.texture = Some(key.clone());
        }
    }

    let stem = path.file_stem().map_or_else(
        || "imported".to_string(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    let animation_root = (scene.nodes.iter())
        .filter_map(|node| node.element.props.find_prop(fbx::ANIMATION_ROOT))
        .map(|prop| prop.value_str.as_ref().to_string())
        .find(|name| !name.is_empty());
    let settings = &scene.settings;
    let creator: &str = scene.metadata.creator.as_ref();
    // The animation scale kjk's export wrote for a KOTOR body, 1 for any
    // other file.
    let animation_scale = (scene.nodes.iter())
        .filter_map(|node| node.element.props.find_prop(fbx::ANIMATION_SCALE))
        .map(|prop| prop.value_vec4.x as f32)
        .find(|scale| scale.is_finite() && *scale > 0.0)
        .unwrap_or(1.0);
    let (animations, notes) = read_clips(&scene, &skeleton, animation_scale);
    Ok(animated_from_root(Imported {
        model: ModelIr {
            name: stem.clone(),
            supermodel: None,
            nodes: std::iter::once(NodeIr {
                name: stem,
                parent: None,
                translation: [0.0; 3],
                rotation: [0.0, 0.0, 0.0, 1.0],
                world: IDENTITY,
                animated: false,
            })
            .chain(skeleton.into_iter().map(|(_, node)| node))
            .collect(),
            meshes,
            lights: Vec::new(),
            emitters: Vec::new(),
            animations,
            animation_scale,
            affected_by_fog: true,
            refusals: Vec::new(),
            folded: Vec::new(),
        },
        textures,
        source: Source {
            file: path.to_path_buf(),
            creator: creator.to_string(),
            unit_meters: settings.original_unit_meters,
            up: original_up(settings),
            notes,
        },
        materials,
        missing,
        texture_files,
        hooks,
        supermodel: (scene.nodes.iter())
            .filter_map(|node| node.element.props.find_prop(fbx::SUPERMODEL))
            .map(|prop| prop.value_str.as_ref().to_string())
            .find(|name| !name.is_empty()),
        animation_root,
        game: (scene.nodes.iter())
            .filter_map(|node| node.element.props.find_prop(fbx::GAME))
            .map(|prop| prop.value_str.as_ref().to_string())
            .find(|key| !key.is_empty()),
    }))
}

/// The file's animations as KOTOR clips: each animation stack, such as a
/// Blender action, a clip of its name (lowercased, and without the
/// `Armature|` Blender puts in front) and its length. The clip keys each
/// bone of `skeleton` (the import's nodes, after the model's own) that
/// moves in it, at each time any of the stack's curves has a key: its
/// place as an offset from its rest place, and its turn, in its parent's
/// space, as kjk poses a body (`AnimationIr::local`). A bone that stays at
/// rest the whole clip has no keys. A file with no skeleton has no clips.
/// The place offsets are divided by `animation_scale`, the body's, as the
/// game multiplies them by it.
///
/// A bone the stack does not animate stays at rest, wherever the file's
/// scene stands it. Blender writes each action once for each object it
/// exports, each a stack of its own (`Armature|walk`, `rhand|walk`). Of the
/// stacks of one name, the clip is read from the one that animates the
/// most nodes of the skeleton.
///
/// Also a note for each two actions whose names differ only in capitals,
/// such as `Wave` and `wave`: a clip's name has none, so only one of them
/// is kept.
fn read_clips(
    scene: &ufbx::Scene,
    skeleton: &[(u32, NodeIr)],
    animation_scale: f32,
) -> (Vec<asset_odyssey::anim::AnimationIr>, Vec<String>) {
    use asset_odyssey::anim::{AnimationIr, NodeTrack};
    if skeleton.is_empty() {
        return (Vec::new(), Vec::new());
    }
    // Each clip's name as the file writes it, without Blender's object in
    // front, to tell two actions apart from one action written twice.
    let mut written_as: HashMap<String, String> = HashMap::new();
    let mut notes = Vec::new();
    let at_in_scene: HashMap<u32, usize> = (scene.nodes.iter().enumerate())
        .map(|(at, node)| (node.element.typed_id, at))
        .collect();
    let mut clips: Vec<(usize, asset_odyssey::anim::AnimationIr)> = Vec::new();
    for stack in scene.anim_stacks.iter() {
        // The nodes the stack's curves move.
        let moved: std::collections::HashSet<u32> = (stack.layers.iter())
            .flat_map(|layer| layer.anim_props.iter())
            .map(|prop| prop.element.element_id)
            .collect();
        let moved_here: Vec<bool> = (skeleton.iter())
            .map(|(id, _)| {
                (at_in_scene.get(id))
                    .is_some_and(|&at| moved.contains(&scene.nodes[at].element.element_id))
            })
            .collect();
        let (begin, end) = (stack.time_begin, stack.time_end.max(stack.time_begin));
        // Every key time of the stack's curves, within its span.
        let mut times: Vec<f64> = (stack.layers.iter())
            .flat_map(|layer| layer.anim_values.iter())
            .flat_map(|value| value.curves.iter().flatten())
            .flat_map(|curve| curve.keyframes.iter().map(|key| key.time))
            .filter(|time| *time >= begin - 1e-6 && *time <= end + 1e-6)
            .collect();
        times.push(begin);
        times.sort_by(f64::total_cmp);
        times.dedup_by(|b, a| (*b - *a).abs() < 1e-4);
        // Each bone's place and turn at each time.
        let mut keys: Vec<Vec<BoneKey>> = vec![Vec::new(); skeleton.len()];
        for &time in &times {
            // Each node's place in the file's space at this time, from its
            // parents' down (`posed_world`): only the nodes the skeleton
            // needs are posed. Posing the whole scene, meshes and all, took
            // 10 minutes for a body with 267 clips.
            let mut posed: Vec<Option<ufbx::Matrix>> = vec![None; scene.nodes.len()];
            let mut worlds: Vec<ufbx::Matrix> = vec![identity_matrix()];
            for (k, (id, node)) in skeleton.iter().enumerate() {
                let world = (at_in_scene.get(id)).map_or_else(identity_matrix, |&at| {
                    without_scale(&posed_world(scene, &stack.anim, time, at, &mut posed))
                });
                worlds.push(world);
                if !moved_here[k] {
                    keys[k].push(((time - begin) as f32, node.translation, node.rotation));
                    continue;
                }
                let parent = node.parent.unwrap_or(0);
                let local = ufbx::matrix_to_transform(&ufbx::matrix_mul(
                    &ufbx::matrix_invert(&worlds[parent.min(worlds.len() - 1)]),
                    &world,
                ));
                let (p, q) = (local.translation, local.rotation);
                keys[k].push((
                    (time - begin) as f32,
                    [p.x as f32, p.y as f32, p.z as f32],
                    [q.x as f32, q.y as f32, q.z as f32, q.w as f32],
                ));
            }
        }
        let tracks = (skeleton.iter().zip(keys))
            .filter(|((_, node), _)| node.animated)
            .filter_map(|((_, node), keys)| {
                let rest = node.translation;
                let turn = node.rotation;
                let moves = keys.iter().any(|(_, place, quat)| {
                    let off = (0..3)
                        .map(|i| (place[i] - rest[i]).abs())
                        .fold(0.0_f32, f32::max);
                    let dot: f32 = (0..4).map(|i| quat[i] * turn[i]).sum();
                    off > 1e-5 || dot.abs() < 1.0 - 1e-6
                });
                moves.then(|| NodeTrack {
                    node: node.name.clone(),
                    positions: (keys.iter())
                        .map(|(at, place, _)| {
                            (
                                *at,
                                [0, 1, 2].map(|i| (place[i] - rest[i]) / animation_scale),
                            )
                        })
                        .collect(),
                    orientations: keys.iter().map(|(at, _, quat)| (*at, *quat)).collect(),
                })
            })
            .collect();
        let name: &str = stack.element.name.as_ref();
        let as_written = name.rsplit('|').next().unwrap_or(name).trim().to_string();
        let name = as_written.to_ascii_lowercase();
        match written_as.get(&name) {
            Some(before) if *before != as_written => {
                let note = format!(
                    "The actions {before} and {as_written} are read as one clip, {name}, as a \
                     clip's name has no capitals. The one that moves more bones is kept. Rename \
                     one of them in Blender to keep both."
                );
                if !notes.contains(&note) {
                    notes.push(note);
                }
            }
            Some(_) => {}
            None => {
                written_as.insert(name.clone(), as_written.clone());
            }
        }
        let animates = moved_here.iter().filter(|moved| **moved).count();
        if let Some(at) = clips.iter().position(|(_, clip)| clip.name == name) {
            if clips[at].0 >= animates {
                continue;
            }
            clips.remove(at);
        }
        clips.push((
            animates,
            AnimationIr {
                name,
                length: (end - begin) as f32,
                transition: CLIP_TRANSITION,
                root: None,
                tracks,
                settings: Vec::new(),
                events: Vec::new(),
            },
        ));
    }
    (clips.into_iter().map(|(_, clip)| clip).collect(), notes)
}

/// Node `at` of `scene` (its index in `scene.nodes`) in the file's space,
/// as `anim` poses it at `time`: its parent's place times its own place in
/// its parent's (`ufbx::evaluate_transform`). Each node posed is kept in
/// `posed`, so a parent is posed once for all its children.
fn posed_world(
    scene: &ufbx::Scene,
    anim: &ufbx::Anim,
    time: f64,
    at: usize,
    posed: &mut [Option<ufbx::Matrix>],
) -> ufbx::Matrix {
    if let Some(known) = posed[at] {
        return known;
    }
    let node = &scene.nodes[at];
    let local = ufbx::transform_to_matrix(&ufbx::evaluate_transform(anim, node, time));
    let world = match node.parent.as_ref() {
        Some(parent) => {
            let above = posed_world(scene, anim, time, parent.element.typed_id as usize, posed);
            ufbx::matrix_mul(&above, &local)
        }
        None => local,
    };
    posed[at] = Some(world);
    world
}

/// A bone's key read from a file: its time (seconds from the clip's
/// start), its place and its turn in its parent's space.
type BoneKey = (f32, [f32; 3], [f32; 4]);

/// How long a clip read from a file blends in from the clip before it
/// (seconds), as most of the games' clips do.
const CLIP_TRANSITION: f32 = 0.25;

/// `imported` with only its animation root and the nodes under it
/// animated, where the file names a root that is one of its nodes. A head
/// rigged on a KOTOR head so takes no clip keys above its neck.
fn animated_from_root(mut imported: Imported) -> Imported {
    let nodes = &mut imported.model.nodes;
    let Some(root) = (imported.animation_root.as_ref()).and_then(|name| {
        nodes
            .iter()
            .position(|node| node.name.eq_ignore_ascii_case(name))
    }) else {
        return imported;
    };
    let under: Vec<bool> = (0..nodes.len())
        .map(|index| {
            let mut at = Some(index);
            while let Some(node) = at {
                if node == root {
                    return true;
                }
                at = nodes[node].parent;
            }
            false
        })
        .collect();
    for (node, under) in nodes.iter_mut().zip(under) {
        node.animated = under;
    }
    imported
}

/// The triangles of one material's faces of `mesh`, in the model's space.
/// A corner that shares its place, normal and texture place with another
/// is one vertex.
fn part_mesh(
    mesh: &ufbx::Mesh,
    part: &ufbx::MeshPart,
    (to_world, normals_to_world): (&ufbx::Matrix, &ufbx::Matrix),
    texture: Option<String>,
    skin: Option<(&ufbx::SkinDeformer, &[Option<usize>])>,
) -> MeshIr {
    // The mesh's joints: the model nodes its skin's clusters bind, each
    // once, and each cluster's place among them.
    let mut joints: Vec<usize> = Vec::new();
    let slot_of: Vec<Option<u16>> = skin.map_or_else(Vec::new, |(_, clusters)| {
        (clusters.iter())
            .map(|joint| {
                let joint = (*joint)?;
                let slot = joints
                    .iter()
                    .position(|known| *known == joint)
                    .unwrap_or_else(|| {
                        joints.push(joint);
                        joints.len() - 1
                    });
                u16::try_from(slot).ok()
            })
            .collect()
    });
    let mut vertex_joints: Vec<[u16; 4]> = Vec::new();
    let mut vertex_weights: Vec<[f32; 4]> = Vec::new();
    let mut built = MeshIr {
        node: 0,
        positions: Vec::new(),
        normals: Vec::new(),
        uv1: Vec::new(),
        uv2: Vec::new(),
        indices: Vec::new(),
        texture,
        lightmap: None,
        transparency_hint: 0,
        skinned: false,
        shadow: true,
        self_illum: [0.0; 3],
        alpha: 1.0,
        ambient: [1.0; 3],
        diffuse: [1.0; 3],
        uv_scroll: None,
        skin: None,
        dangly: None,
        referenced: false,
    };
    let has_uv = mesh.vertex_uv.exists;
    let mut corners: HashMap<(u32, u32, u32), u32> = HashMap::new();
    let mut triangle = vec![0u32; mesh.max_face_triangles * 3];
    for &face in part.face_indices.iter() {
        let face = mesh.faces[face as usize];
        let count = mesh.triangulate_face(&mut triangle, face) as usize;
        for &corner in &triangle[..count * 3] {
            let at = corner as usize;
            let key = (
                mesh.vertex_position.indices[at],
                mesh.vertex_normal.indices[at],
                if has_uv {
                    mesh.vertex_uv.indices[at]
                } else {
                    0
                },
            );
            let vertex = *corners.entry(key).or_insert_with(|| {
                let place = ufbx::transform_position(to_world, mesh.vertex_position[at]);
                let normal = ufbx::transform_direction(normals_to_world, mesh.vertex_normal[at]);
                let length =
                    (normal.x * normal.x + normal.y * normal.y + normal.z * normal.z).sqrt();
                let normal = if length > 0.0 {
                    [normal.x / length, normal.y / length, normal.z / length]
                } else {
                    [0.0, 0.0, 1.0]
                };
                // An FBX texture place counts up from the image's bottom
                // row; kjk's counts down from its top row, as the image is
                // decoded.
                let uv = if has_uv {
                    let uv = mesh.vertex_uv[at];
                    [uv.x as f32, 1.0 - uv.y as f32]
                } else {
                    [0.0, 0.0]
                };
                built
                    .positions
                    .push([place.x as f32, place.y as f32, place.z as f32]);
                built.normals.push(normal.map(|part| part as f32));
                built.uv1.push(uv);
                if let Some((skin, _)) = skin {
                    // The four bones that move the vertex most, their
                    // weights made to add up to one.
                    let vertex = mesh.vertex_position.indices[at] as usize;
                    let mut found: Vec<(u16, f32)> = (skin.vertices.get(vertex).into_iter())
                        .flat_map(|vertex| {
                            let begin = vertex.weight_begin as usize;
                            (begin..begin + vertex.num_weights as usize)
                                .filter_map(|at| skin.weights.get(at))
                        })
                        .filter_map(|weight| {
                            let slot = (*slot_of.get(weight.cluster_index as usize)?)?;
                            Some((slot, weight.weight as f32))
                        })
                        .collect();
                    found.sort_by(|a, b| b.1.total_cmp(&a.1));
                    found.truncate(4);
                    let total: f32 = found.iter().map(|(_, weight)| weight).sum();
                    let (mut slots, mut weights) = ([0u16; 4], [0f32; 4]);
                    for (k, (slot, weight)) in found.into_iter().enumerate() {
                        slots[k] = slot;
                        weights[k] = if total > 0.0 { weight / total } else { 0.0 };
                    }
                    vertex_joints.push(slots);
                    vertex_weights.push(weights);
                }
                (built.positions.len() - 1) as u32
            });
            built.indices.push(vertex);
        }
    }
    if skin.is_some() && !joints.is_empty() {
        built.skinned = true;
        built.skin = Some(asset_odyssey::model::SkinIr {
            joints,
            // Filled in by `import`, which knows the bones' places.
            inverse_binds: Vec::new(),
            rest_inverse_binds: Vec::new(),
            vertex_joints,
            vertex_weights,
        });
    }
    built
}

/// `m` with each of its first three columns made one long: its turn and
/// place, without its scale.
fn without_scale(m: &ufbx::Matrix) -> ufbx::Matrix {
    let unit = |x: f64, y: f64, z: f64| {
        let length = (x * x + y * y + z * z).sqrt();
        if length > 0.0 {
            (x / length, y / length, z / length)
        } else {
            (x, y, z)
        }
    };
    let (m00, m10, m20) = unit(m.m00, m.m10, m.m20);
    let (m01, m11, m21) = unit(m.m01, m.m11, m.m21);
    let (m02, m12, m22) = unit(m.m02, m.m12, m.m22);
    ufbx::Matrix {
        m00,
        m10,
        m20,
        m01,
        m11,
        m21,
        m02,
        m12,
        m22,
        m03: m.m03,
        m13: m.m13,
        m23: m.m23,
    }
}

/// `IDENTITY` as ufbx keeps a matrix.
fn identity_matrix() -> ufbx::Matrix {
    ufbx::Matrix {
        m00: 1.0,
        m10: 0.0,
        m20: 0.0,
        m01: 0.0,
        m11: 1.0,
        m21: 0.0,
        m02: 0.0,
        m12: 0.0,
        m22: 1.0,
        m03: 0.0,
        m13: 0.0,
        m23: 0.0,
    }
}

/// A ufbx matrix as the games keep one: rows first, the place in the last
/// column.
fn rows(m: &ufbx::Matrix) -> asset_odyssey::model::Matrix {
    let r = |value: f64| value as f32;
    [
        [r(m.m00), r(m.m01), r(m.m02), r(m.m03)],
        [r(m.m10), r(m.m11), r(m.m12), r(m.m13)],
        [r(m.m20), r(m.m21), r(m.m22), r(m.m23)],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// A texture's file name, without its folders.
fn file_name(texture: &ufbx::Texture) -> String {
    let relative: &str = texture.relative_filename.as_ref();
    let whole: &str = texture.filename.as_ref();
    let named = if relative.is_empty() { whole } else { relative };
    let name = named.rsplit(['/', '\\']).next().unwrap_or(named);
    if name.is_empty() {
        let element: &str = texture.element.name.as_ref();
        element.to_string()
    } else {
        name.to_string()
    }
}

/// A texture's file name without its extension, lower case.
fn file_stem(texture: &ufbx::Texture) -> String {
    let name = file_name(texture);
    let stem = name
        .rsplit_once('.')
        .map_or(name.as_str(), |(stem, _)| stem);
    stem.to_ascii_lowercase()
}

/// The file on disk that holds a texture's image, found as `texture_bytes`
/// finds it; `None` for an image inside the FBX file, or a file not found.
fn texture_file(texture: &ufbx::Texture, folder: &Path) -> Option<PathBuf> {
    let inside: &[u8] = &texture.content;
    if !inside.is_empty() {
        return None;
    }
    let absolute: &str = texture.absolute_filename.as_ref();
    let relative: &str = texture.relative_filename.as_ref();
    [
        PathBuf::from(absolute),
        folder.join(relative),
        folder.join(file_name(texture)),
    ]
    .into_iter()
    .find(|path| !path.as_os_str().is_empty() && path.is_file())
}

/// A texture's image file as it is stored: the one inside the FBX file when
/// it has one, else the file it names, found where the file says, then
/// beside the FBX file. The path of the file read, when it was one.
fn texture_bytes(
    texture: &ufbx::Texture,
    folder: &Path,
) -> Result<(Vec<u8>, Option<PathBuf>), String> {
    let inside: &[u8] = &texture.content;
    if !inside.is_empty() {
        return Ok((inside.to_vec(), None));
    }
    let absolute: &str = texture.absolute_filename.as_ref();
    let relative: &str = texture.relative_filename.as_ref();
    let candidates = [
        PathBuf::from(absolute),
        folder.join(relative),
        folder.join(file_name(texture)),
    ];
    (candidates.iter())
        .filter(|path| !path.as_os_str().is_empty())
        .find_map(|path| Some((std::fs::read(path).ok()?, Some(path.clone()))))
        .ok_or_else(|| "the file is not where the model says, nor beside the model".to_string())
}

/// What a material's map is for, by the property that names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapKind {
    Color,
    Normal,
    Roughness,
    Metallic,
    Other,
}

impl MapKind {
    /// The kind a map's property names: "DiffuseColor" and "BaseColor" a
    /// color, "NormalMap" and "Bump" a normal map, "ShininessExponent" and
    /// "Roughness" a roughness map, "ReflectionFactor" and "Metalness" a
    /// metallic map. Programs name them so when they write PBR maps into
    /// an FBX file's older material (Blender's writer does).
    pub fn of(property: &str) -> MapKind {
        let property = property.to_ascii_lowercase();
        let has = |words: &[&str]| words.iter().any(|word| property.contains(word));
        if has(&["normal", "bump"]) {
            MapKind::Normal
        } else if has(&["rough", "shininess"]) {
            MapKind::Roughness
        } else if has(&["metal", "reflection"]) {
            MapKind::Metallic
        } else if has(&["diffuse", "basecolor", "base_color", "albedo"]) {
            MapKind::Color
        } else {
            MapKind::Other
        }
    }
}

/// One map of a material, as its file stores it.
pub struct MapImage {
    pub material: String,
    pub property: String,
    pub kind: MapKind,
    pub bytes: Vec<u8>,
}

/// Every map the materials of the model at `path` name, as their files
/// store them, for an export to carry beside the model. A map whose file
/// is not found is left out.
pub fn map_images(path: &Path) -> Result<Vec<MapImage>, String> {
    let shown = path.display();
    let name = path
        .to_str()
        .ok_or(format!("{shown}: the path is not text"))?;
    let scene = ufbx::load_file(name, ufbx::LoadOpts::default())
        .map_err(|error| format!("{shown}: {}", error.description.as_ref() as &str))?;
    let folder = path.parent().unwrap_or(Path::new("."));
    let mut images = Vec::new();
    for material in scene.materials.iter() {
        let material_name: &str = material.element.name.as_ref();
        for map in material.textures.iter() {
            let property: &str = map.material_prop.as_ref();
            if let Ok((bytes, _)) = texture_bytes(&map.texture, folder) {
                images.push(MapImage {
                    material: material_name.to_string(),
                    property: property.to_string(),
                    kind: MapKind::of(property),
                    bytes,
                });
            }
        }
    }
    Ok(images)
}

/// A texture's image: the one inside the FBX file when it has one, else
/// the file it names, found where the file says, then beside the FBX file.
/// The path of the file read, when it was one.
fn read_texture(
    texture: &ufbx::Texture,
    folder: &Path,
) -> Result<(TextureIr, Option<PathBuf>), String> {
    let (bytes, file) = texture_bytes(texture, folder)?;
    let decoded = image::load_from_memory(&bytes).map_err(|error| error.to_string())?;
    let alpha = decoded.color().has_alpha();
    let rgba = decoded.to_rgba8();
    let read = TextureIr {
        width: rgba.width(),
        height: rgba.height(),
        encoding: Encoding::Rgba8,
        mips: vec![rgba.into_raw()],
        cube: false,
        frames: 1,
        facts: TextureFacts {
            alpha,
            ..TextureFacts::default()
        },
        faces: Vec::new(),
        frame_mips: Vec::new(),
    };
    Ok((read, file))
}

/// The file's up axis before ufbx converted it: the program's own, as the
/// file names it, else the file's `UpAxis` and `UpAxisSign` settings.
/// Blender writes its own as unknown and gives the file's as +Y.
fn original_up(settings: &ufbx::SceneSettings) -> &'static str {
    let axis = match settings.original_axis_up {
        ufbx::CoordinateAxis::Unknown => {
            let int = |name: &str| settings.props.find_prop(name).map(|prop| prop.value_int);
            let negative = int("UpAxisSign").is_some_and(|sign| sign < 0);
            match (int("UpAxis"), negative) {
                (Some(0), false) => ufbx::CoordinateAxis::PositiveX,
                (Some(0), true) => ufbx::CoordinateAxis::NegativeX,
                (Some(1), false) => ufbx::CoordinateAxis::PositiveY,
                (Some(1), true) => ufbx::CoordinateAxis::NegativeY,
                (Some(2), false) => ufbx::CoordinateAxis::PositiveZ,
                (Some(2), true) => ufbx::CoordinateAxis::NegativeZ,
                _ => ufbx::CoordinateAxis::Unknown,
            }
        }
        axis => axis,
    };
    match axis {
        ufbx::CoordinateAxis::PositiveX => "+X",
        ufbx::CoordinateAxis::NegativeX => "-X",
        ufbx::CoordinateAxis::PositiveY => "+Y",
        ufbx::CoordinateAxis::NegativeY => "-Y",
        ufbx::CoordinateAxis::PositiveZ => "+Z",
        ufbx::CoordinateAxis::NegativeZ => "-Z",
        ufbx::CoordinateAxis::Unknown => "unknown",
    }
}
