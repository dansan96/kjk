//! The model viewer (`kjk-level-editor --models GAME MODEL`): one model of
//! KOTOR 1, KOTOR 2 or Jedi Academy, or a model made in another program
//! (`--models fbx PATH`, read by `model_edit::import`), drawn above a grid
//! in meters, with its size, its triangles and its textures in a panel
//! beside it. The picker's Models tab starts it (`picker`).
//!
//! A second model, of any of the three games, can be shown with it to
//! compare them: beside the first along X, or over it at the same origin.
//! The panel then gives both models' sizes and counts, and the second's
//! over the first's. The Compare field suggests the installed models whose
//! names hold what is typed, read on a thread of their own (`Catalog`).
//!
//! The camera orbits the model. A drag with the left mouse button turns
//! the camera around the model. A drag with the right or middle button
//! moves the point it turns around. The wheel moves the camera closer or
//! further, and F frames the model again.
//!
//! The model is drawn as the game draws a lone model (`kjk view`): a KOTOR
//! model by `kjk_game::viewer::load_model`, a Jedi Academy GLM by
//! `kjk_game::viewer_ja::load`, and a Jedi Academy MD3 as a prop of a level
//! is (`kjk_game::project_props`). All three are in meters, Z up, the
//! KOTOR games' own space.

use std::collections::BTreeMap;

use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};
use kjk_game::held_pose::{self, Grip, Holder, Stance};
use kjk_game::scene::{
    FlyCamera, FlyControls, SceneContent, SceneModel, game_to_bevy, placement, to_mat4,
};
use kjk_game::viewer::{LoadedScene, Placed};
use transform_gizmo_egui::math::Transform as GizmoTransform;
use transform_gizmo_egui::{
    EnumSet, Gizmo, GizmoConfig, GizmoInteraction, GizmoMode, GizmoOrientation,
};
use vfs::Game;
use vfs::resolver::TextureQuality;

use crate::model_list::{self, Listed};
use crate::theme;
use model_edit::project::{Adjustment, ExportSettings, JointFit, ModelProject};

/// How far the camera turns for each pixel the mouse is dragged, radians.
const TURN_PER_PIXEL: f32 = 0.008;
/// How far the point the camera turns around moves for each pixel the
/// mouse is dragged, as a part of the camera's distance.
const PAN_PER_PIXEL: f32 = 0.0015;
/// How much closer one step of the wheel takes the camera.
const ZOOM_PER_STEP: f32 = 0.9;
/// How many pixels a touchpad scrolls for one step of a wheel.
const PIXELS_PER_STEP: f32 = 40.0;
/// The nearest and furthest the camera may be from the point it turns
/// around, meters.
const NEAREST: f32 = 0.05;
const FURTHEST: f32 = 500.0;
/// The steepest the camera may look down or up, radians (just short of
/// straight down or up, where the camera's up would flip).
const STEEPEST: f32 = 1.55;
/// The gap between two models side by side, as a part of the wider one's
/// width, and at least this many meters.
const SIDE_GAP: f32 = 0.5;
/// The most models the viewer shows at once: the first and 7 compared with
/// it.
const MOST_MODELS: usize = 8;
const MIN_SIDE_GAP: f32 = 0.1;
/// How many characters of a model's name the panel shows.
const NAME_SHOWN: usize = 28;
/// How far from the far end of a model's longest side its muzzle's
/// vertices lie, as a part of that side's length (`Part::muzzle`).
const MUZZLE_DEPTH: f32 = 0.02;
/// A hook's marker's size, as a part of the shown box's largest side.
const MARKER_SIZE: f32 = 0.06;
/// The largest scale the Transform tab gives a model.
const MOST_SCALE: f32 = 1000.0;
/// How many installed models the Compare field suggests at most.
const SUGGESTIONS: usize = 12;
/// The shortest model, meters, that a character holds as a rifle when no
/// grip is named (`ModelView::guessed_grip`). K1's blaster pistol is about
/// 0.25 m long and its blaster rifle about 0.7 m.
const RIFLE_LENGTH: f32 = 0.45;
/// The gizmo's steps with Snap on: 1 cm, 15° and 10%.
const SNAP_M: f32 = 0.01;
const SNAP_DEG: f32 = 15.0;
const SNAP_SCALE: f32 = 0.1;
/// How many adjustments `undo` can take back.
const UNDO_MOST: usize = 100;
/// The farthest the cursor may move between the left button going down and
/// coming up, in pixels, for a click rather than a drag (`pick_clicks`).
const CLICK_MOST: f32 = 4.0;
/// Why another model cannot become the first while a rig runs.
const RIGGING_NOW: &str =
    "The active model is being rigged. Wait until the rig is done before choosing another model.";
/// Why a pose or a clip is refused while the mesh is edited.
const EDITING_AT_REST: &str =
    "The mesh is edited at rest. Choose Object in the top bar to pose the model or play a clip.";
/// How near a click must be to a vertex to select it (logical pixels).
const VERTEX_NEAR: f32 = 8.0;
/// How near a click on a triangle must be to one of its corners to select
/// that corner alone: the corner's share of the click's place, from 0 at
/// the far edge to 1 at the corner.
const CORNER_SHARE: f32 = 0.75;
/// The most selected vertices drawn as dots.
const DOTS_MOST: usize = 20_000;
/// How far Next frame moves a KOTOR clip (seconds): a frame at 30 frames a
/// second, as the games' clips are keyed.
const CLIP_FRAME_S: f32 = 1.0 / 30.0;
/// How near a click must be to a joint to pick it (logical pixels).
const JOINT_NEAR: f32 = 10.0;
/// Hits along a pick's ray closer together than this, meters, are one
/// surface: two triangles that share an edge (`ModelView::pick_point`).
const SAME_HIT: f32 = 0.0005;
/// The farthest a change of the origin alone may move the model, meters,
/// for the camera to stay where it is (`ModelView::adjust`).
const KEEP_CAMERA_BELOW: f32 = 0.1;
/// The colors of a hook's marker and of a compared model's origin's.
const HOOK_COLOR: [u8; 3] = [255, 140, 26];
const GRIP_COLOR: [u8; 3] = [40, 210, 230];
/// The color of the first model's bones (`bone_lines`). A compared
/// model's bones are drawn in `GRIP_COLOR`.
const BONE_COLOR: [u8; 3] = [255, 215, 60];
/// The guns of K1 a posed body holds (`ModelView::pose_bodies`): its
/// blaster rifle and its blaster pistol.
const POSE_RIFLE: &str = "w_blstrrfl_001";
const POSE_PISTOL: &str = "w_blstrpstl_001";
/// How far the camera is from the hand that holds the model, meters
/// (`ModelView::framing`).
const HELD_DISTANCE: f32 = 1.6;
/// Below this size, meters, the grid also has a line every 10 centimeters.
const FINE_GRID_BELOW: f32 = 3.0;

/// Where the camera is: the point it turns around (game space), its turn
/// around Z and its height angle (radians), and its distance (meters).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Orbit {
    target: Vec3,
    yaw: f32,
    pitch: f32,
    distance: f32,
}

impl Orbit {
    /// The camera's place in game space.
    fn eye(&self) -> Vec3 {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        self.target + Vec3::new(cos_pitch * cos_yaw, cos_pitch * sin_yaw, sin_pitch) * self.distance
    }

    fn transform(&self) -> Transform {
        let rotation = game_to_bevy();
        Transform::from_translation(rotation * self.eye())
            .looking_at(rotation * self.target, Vec3::Y)
    }
}

/// What the panel says about the model.
#[derive(Debug, Clone, Default)]
struct Facts {
    /// The box the model's meshes fill, game space, meters.
    min: Vec3,
    max: Vec3,
    triangles: usize,
    vertices: usize,
    meshes: usize,
    /// The textures the meshes name, once each.
    textures: Vec<String>,
    /// The textures the game's files do not hold.
    missing: Vec<String>,
}

impl Facts {
    fn of(scene: &LoadedScene) -> Facts {
        let mut facts = Facts {
            min: Vec3::splat(f32::MAX),
            max: Vec3::splat(f32::MIN),
            missing: scene.missing.clone(),
            ..Facts::default()
        };
        for placed in &scene.models {
            for mesh in &placed.ir.meshes {
                let world = placement(placed) * to_mat4(&placed.ir.nodes[mesh.node].world);
                for point in &mesh.positions {
                    let point = world.transform_point3(Vec3::from_array(*point));
                    facts.min = facts.min.min(point);
                    facts.max = facts.max.max(point);
                }
                facts.triangles += mesh.indices.len() / 3;
                facts.vertices += mesh.positions.len();
                facts.meshes += 1;
                facts.textures.extend(mesh.texture.clone());
            }
        }
        if facts.min.x > facts.max.x {
            (facts.min, facts.max) = (Vec3::ZERO, Vec3::ZERO);
        }
        facts.textures.sort();
        facts.textures.dedup();
        facts
    }

    fn size(&self) -> Vec3 {
        self.max - self.min
    }

    /// The camera that frames the model: from its front (models face the
    /// game's +Y), a little to the side and above, far enough to fit it,
    /// as `kjk view` frames a lone model.
    fn framing(&self) -> Orbit {
        let from = Vec3::new(0.55, 1.0, 0.35).normalize();
        let radius = (self.size().length() / 2.0).max(0.1);
        Orbit {
            target: (self.min + self.max) / 2.0,
            yaw: from.y.atan2(from.x),
            pitch: from.z.asin(),
            distance: radius * 2.6,
        }
    }
}

/// How two models stand when they are compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layout {
    /// The second model stands beside the first, further along X.
    SideBySide,
    /// Both models stand at the same origin.
    Overlay,
}

impl Layout {
    fn key(self) -> &'static str {
        match self {
            Layout::SideBySide => "side",
            Layout::Overlay => "overlay",
        }
    }
}

/// What `--models` and `edit compare` take in place of a game, for a model
/// read from a file of another program.
const FILE_KEY: &str = "fbx";
/// What `--models` and `edit compare` take in place of a game, for a model
/// project (`model_edit::project`).
const PROJECT_KEY: &str = "project";

/// Where a model the viewer shows comes from.
enum From {
    Game(Game),
    /// A file of another program, with what the file says about itself and
    /// every map its materials name.
    File {
        source: model_edit::Source,
        materials: Vec<model_edit::MaterialFacts>,
    },
}

/// How a model from a file is fitted to the games: the point of the model
/// as read that becomes its origin, then a turn around that origin, then a
/// scale. The model's own vertices are not changed; the adjustment is its
/// placement in the scene (`Placed::attach`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Adjust {
    /// The point of the model as read, in meters, that is the origin.
    origin: Vec3,
    turn: Quat,
    scale: f32,
}

impl Default for Adjust {
    fn default() -> Adjust {
        Adjust {
            origin: Vec3::ZERO,
            turn: Quat::IDENTITY,
            scale: 1.0,
        }
    }
}

impl Adjust {
    /// From the model as read to the model as shown.
    fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(Vec3::splat(self.scale), self.turn, Vec3::ZERO)
            * Mat4::from_translation(-self.origin)
    }

    /// The adjustment a model project keeps.
    fn from_saved(saved: Adjustment) -> Adjust {
        Adjust {
            origin: Vec3::from_array(saved.origin),
            turn: Quat::from_array(saved.turn).normalize(),
            scale: saved.scale,
        }
    }

    fn to_saved(self) -> Adjustment {
        Adjustment {
            origin: self.origin.to_array(),
            turn: self.turn.to_array(),
            scale: self.scale,
        }
    }

    /// The adjustment that keeps this one's turn and scale and makes the
    /// point now shown at `shown` the origin.
    fn with_origin_at(self, shown: Vec3) -> Adjust {
        Adjust {
            origin: self.matrix().inverse().transform_point3(shown),
            ..self
        }
    }
}

/// `matrix` as the games' models keep a matrix: `[row][column]`, as
/// `kjk_game::scene::to_mat4` reads one.
fn game_matrix(matrix: Mat4) -> asset_odyssey::model::Matrix {
    let columns = matrix.to_cols_array_2d();
    let mut rows = [[0.0; 4]; 4];
    for (column, values) in columns.iter().enumerate() {
        for (row, value) in values.iter().enumerate() {
            rows[row][column] = *value;
        }
    }
    rows
}

/// One model the viewer shows, as read, at its own origin.
struct Part {
    from: From,
    /// A game model's name, or the file's path.
    name: String,
    /// For a KOTOR model that only a level's own archives hold: that level.
    level: Option<String>,
    scene: LoadedScene,
    /// The facts of the model as shown, after `adjust`.
    facts: Facts,
    /// A model from a file: how it is fitted to the games. Always the
    /// default for a game's model.
    adjust: Adjust,
    /// A model from a file: the texture files read beside it, which a new
    /// project copies.
    texture_files: Vec<std::path::PathBuf>,
    /// A model from a file kept in a model project: that project. Each
    /// adjustment is saved into it at once.
    project: Option<ModelProject>,
    /// A model from a file: its hooks, each a name and a point of the model
    /// as read, so it moves with the model as the adjustment changes.
    hooks: Vec<(String, Vec3)>,
    /// The body this model hangs on, as a head hangs at its body's
    /// `headhook` (an index into `ModelView::parts`), while it hangs.
    hung_on: Option<usize>,
}

impl Part {
    /// A hook's point of the model as read, as the model is shown.
    fn shown_hook(&self, point: Vec3) -> Vec3 {
        self.adjust.matrix().transform_point3(point)
    }

    /// The model's hooks as the project keeps them.
    fn saved_hooks(&self) -> Vec<(String, [f32; 3])> {
        (self.hooks.iter())
            .map(|(name, point)| (name.clone(), point.to_array()))
            .collect()
    }

    /// Where a gun's shots leave it, as the model is shown: the middle of
    /// the end of its longest side that lies further from the origin (the
    /// grip). The middle is the average of the vertices within
    /// `MUZZLE_DEPTH` of that end, as a part of the model's length.
    fn muzzle(&self) -> Option<Vec3> {
        let size = self.facts.size();
        let axis = (0..3).max_by(|a, b| size[*a].total_cmp(&size[*b]))?;
        let far = if self.facts.max[axis].abs() >= self.facts.min[axis].abs() {
            self.facts.max[axis]
        } else {
            self.facts.min[axis]
        };
        let depth = size[axis] * MUZZLE_DEPTH;
        let (mut sum, mut count) = (Vec3::ZERO, 0.0f32);
        for placed in &self.scene.models {
            for mesh in &placed.ir.meshes {
                let world = placement(placed) * to_mat4(&placed.ir.nodes[mesh.node].world);
                for point in &mesh.positions {
                    let point = world.transform_point3(Vec3::from_array(*point));
                    if (point[axis] - far).abs() <= depth {
                        sum += point;
                        count += 1.0;
                    }
                }
            }
        }
        (count > 0.0).then(|| {
            let mut middle = sum / count;
            middle[axis] = far;
            middle
        })
    }

    /// `name` of `game` read into a scene of its own. `level` names the
    /// KOTOR level whose archives hold the model, for a model of one level
    /// only.
    fn read(game: Game, name: &str, level: Option<&str>) -> Result<Part, String> {
        let discovery = kjk_game::discover();
        let scene = match game {
            Game::JediAcademy if name.to_ascii_lowercase().ends_with(".md3") => {
                let stack = kjk_game::viewer_ja::stack(&discovery)?;
                let files = kjk_game::viewer_ja::Files::new(&stack);
                let model = kjk_game::project_props::read(&files, name)?;
                let missing = (model.ir.meshes.iter())
                    .filter_map(|mesh| mesh.texture.clone())
                    .filter(|texture| !model.textures.contains_key(texture))
                    .collect();
                LoadedScene {
                    name: name.to_string(),
                    models: vec![Placed::at(model.ir, [0.0; 3])],
                    textures: model.textures,
                    missing,
                    ..LoadedScene::default()
                }
            }
            Game::JediAcademy => kjk_game::viewer_ja::load(&discovery, name, None, None)?,
            Game::Kotor1 | Game::Kotor2 => {
                kjk_game::viewer::load_model(&discovery, game.key(), name, level)?
            }
        };
        Ok(Part {
            from: From::Game(game),
            name: name.to_string(),
            level: level.map(str::to_string),
            facts: Facts::of(&scene),
            scene,
            adjust: Adjust::default(),
            texture_files: Vec::new(),
            project: None,
            hooks: Vec::new(),
            hung_on: None,
        })
    }

    /// The model shown with `adjust`, and its facts measured again.
    fn set_adjust(&mut self, adjust: Adjust) {
        self.adjust = adjust;
        let attach = (adjust != Adjust::default()).then(|| game_matrix(adjust.matrix()));
        for placed in &mut self.scene.models {
            placed.attach = attach;
        }
        self.facts = Facts::of(&self.scene);
    }

    /// The model in the file at `path`, made in another program.
    fn import(path: &str) -> Result<Part, String> {
        let mut imported = model_edit::import(std::path::Path::new(path))?;
        // A body rigged on a KOTOR body names the supermodel its clips come
        // from, as kjk's FBX export wrote it.
        if imported.model.supermodel.is_none() {
            imported.model.supermodel = imported.supermodel.clone();
        }
        // A body (a model with a skinned mesh) is drawn as the game draws a
        // creature's body. Its texture's alpha masks an env map and is
        // never drawn see-through (`material::worn_surface`). A file keeps
        // no TXI to say what the alpha is for, and KOTOR's body textures
        // keep their env-map mask there, which showed the world through
        // the body.
        let worn = (imported.model.meshes.iter())
            .any(|mesh| mesh.skin.is_some())
            .then_some(kjk_game::viewer::WornEnvMap(None));
        let scene = LoadedScene {
            name: path.to_string(),
            models: vec![Placed {
                envmap: worn,
                ..Placed::at(imported.model, [0.0; 3])
            }],
            textures: imported.textures,
            missing: imported.missing,
            ..LoadedScene::default()
        };
        Ok(Part {
            from: From::File {
                source: imported.source,
                materials: imported.materials,
            },
            name: path.to_string(),
            level: None,
            facts: Facts::of(&scene),
            scene,
            adjust: Adjust::default(),
            texture_files: imported.texture_files,
            project: None,
            // The hooks the file marks, as kjk's FBX export writes them.
            hooks: (imported.hooks.iter())
                .map(|(name, point)| (name.clone(), Vec3::from_array(*point)))
                .collect(),
            hung_on: None,
        })
    }

    /// The model project named `name`, its model read from its copy of the
    /// source file and shown as the project adjusts it.
    fn from_project(name: &str) -> Result<Part, String> {
        let root = model_edit::project::root(|var| std::env::var(var).ok())
            .ok_or("no folder for model projects: set KJK_MODEL_PROJECTS or KJK_HOME")?;
        let project = ModelProject::open(&root.join(name))?;
        let source = project.source_path();
        let mut part = Part::import(&source.display().to_string())?;
        part.set_adjust(Adjust::from_saved(project.adjust));
        part.hooks = (project.hooks.iter())
            .map(|(name, point)| (name.clone(), Vec3::from_array(*point)))
            .collect();
        part.project = Some(project);
        Ok(part)
    }

    /// A model named as `--models` and `edit compare` name it: `fbx` and a
    /// file's path, or a game and a model of it.
    fn open(key: &str, name: &str, level: Option<&str>) -> Result<Part, String> {
        if key.eq_ignore_ascii_case(FILE_KEY) {
            return Part::import(name);
        }
        if key.eq_ignore_ascii_case(PROJECT_KEY) {
            return Part::from_project(name);
        }
        let game = Game::from_key(&key.to_ascii_lowercase())
            .ok_or(format!("{key} is not k1, tsl, ja or {FILE_KEY}"))?;
        Part::read(game, name, level)
    }

    /// The name the panel gives the model: a Jedi Academy model's or a
    /// file's name without its folders.
    fn short(&self) -> &str {
        self.name.rsplit(['/', '\\']).next().unwrap_or(&self.name)
    }

    /// `short`, cut to `NAME_SHOWN` characters with an ellipsis, so a long
    /// file name does not widen the panel. The whole name shows on hover.
    fn shown(&self) -> String {
        let short = self.short();
        if short.chars().count() <= NAME_SHOWN {
            short.to_string()
        } else {
            let kept: String = short.chars().take(NAME_SHOWN - 1).collect();
            format!("{kept}…")
        }
    }

    /// The word for where the model is from, in `live.json` and `dump`.
    fn key(&self) -> &'static str {
        match &self.from {
            From::Game(game) => game.key(),
            From::File { .. } => FILE_KEY,
        }
    }

    /// Where the model is from, as the panel says it.
    /// What tells this model apart from the others for a job that runs
    /// on it: its project's name, else its name (a file's path, a game
    /// model's name).
    fn identity(&self) -> String {
        match &self.project {
            Some(project) => format!("the model project {}", project.name),
            None => self.name.clone(),
        }
    }

    fn origin_label(&self) -> String {
        match (&self.from, &self.level) {
            (From::Game(game), Some(level)) => format!("{}, level {level}", game_label(*game)),
            (From::Game(game), None) => game_label(*game).to_string(),
            (From::File { .. }, _) => match &self.project {
                Some(project) => format!("Model project {}", project.name),
                None => "File".to_string(),
            },
        }
    }
}

/// Where an export goes (`ModelView::export`).
enum ExportTo {
    /// A mod folder: the files in its `override/`.
    Mod(String),
    /// A level project, by name: the files in its folder.
    Level(String),
}

/// The file a mod folder of an exported model holds beside `override/`.
const MOD_README: &str = "kjk-model-readme.txt";

/// What a mod folder's readme says.
fn mod_readme(settings: &ExportSettings) -> String {
    format!(
        "A model made with kjk's level editor: {}.\n\n\
         To install it, copy the override folder into the game's own folder,\n\
         beside the game's override folder, and let it merge. Only kjk reads\n\
         its PNG textures.\n",
        settings.model
    )
}

/// A job that makes an export's files on a thread of its own: each file's
/// name and bytes.
type FilesJob = dyn FnOnce() -> Result<Vec<(String, Vec<u8>)>, String> + Send;

/// The version a model's mod manifest gives.
const MOD_VERSION: &str = "1";

/// Writes `project` as `settings` say into `to`. What to say when it is
/// done. Into a mod folder, the files go into its `override/`, with a
/// readme beside it and kjk's list of the mod's files
/// (`kjk-mod-<project>.toml`), so kjk's start-up check names the mod and
/// sees a file another mod brings too. A file the last export listed that
/// this one does not bring is removed, so a name taken out of the variants
/// leaves no model behind. Into a level project, the files go into its
/// folder.
///
/// A body's own clips are compared with the clips of its supermodel chain,
/// read from the game the body is for (the project's, else its file's),
/// or, where neither says, from each of K1 and TSL that has the
/// supermodel. A clip that moves the body as the supermodel's clip of its
/// name does, in each of them, is left out
/// (`model_edit::export::body_clips`). Where no game can be read, or none
/// has the supermodel, every clip of the body's own is written, and the
/// message says why.
fn run_export(
    project: &ModelProject,
    settings: &ExportSettings,
    to: &ExportTo,
) -> Result<String, String> {
    // The supermodel is read from the game the body is for, or, where that
    // is not known, from each of the two games that has it.
    let inherited = |supermodel: &str, game: Option<&str>| -> model_edit::export::Inherited {
        let discovery = kjk_game::discover();
        let (mut chains, mut problems) = (Vec::new(), Vec::new());
        let games = match game.and_then(Game::from_key) {
            Some(game @ (Game::Kotor1 | Game::Kotor2)) => vec![game],
            _ => vec![Game::Kotor1, Game::Kotor2],
        };
        for game in games {
            let read = kjk_game::viewer::resolver(&discovery, game, None).and_then(|resolver| {
                match kjk_game::viewer::model(&resolver, supermodel)? {
                    Some(model) => kjk_game::viewer::chain_clips(&resolver, &model).map(Some),
                    None => Ok(None),
                }
            });
            match read {
                Ok(Some(chain)) => chains.push(chain),
                Ok(None) => {}
                Err(why) => problems.push(format!("{}: {why}", game.key())),
            }
        }
        match (chains.is_empty(), problems.is_empty()) {
            (false, _) => Ok(chains),
            (true, true) => Err(format!("no game has the supermodel {supermodel}")),
            (true, false) => Err(problems.join("; ")),
        }
    };
    let (mut files, clips) =
        model_edit::export::files_with_inherited(project, settings, &inherited)?;
    // The folder the files go into, where a table of an earlier export may
    // be already.
    let target = match to {
        ExportTo::Mod(folder) => std::path::PathBuf::from(folder).join("override"),
        ExportTo::Level(name) => level_edit::folder_of(name, |var| std::env::var(var).ok())?,
    };
    let rows = clip_tables(&clips, &target)?;
    if let Some(rows) = &rows {
        files.push(("animations.2da".to_string(), rows.animations.clone()));
        files.push(("dialoganimations.2da".to_string(), rows.dialog.clone()));
    }
    let clips = clips_said(&clips) + &rows_said(rows.as_ref());
    match to {
        ExportTo::Mod(folder) => {
            let folder = std::path::PathBuf::from(folder);
            let into = folder.join("override");
            std::fs::create_dir_all(&into)
                .and_then(|()| std::fs::write(folder.join(MOD_README), mod_readme(settings)))
                .map_err(|error| format!("{}: {error}", folder.display()))?;
            let listed_at = into.join(level_edit::mods::manifest_file(&project.name));
            let removed = remove_left(&into, &listed_at, &files, "override/")?;
            let written = model_edit::export::write(&into, &files)?;
            let listed: Vec<(String, &[u8])> = (files.iter())
                .map(|(name, bytes)| (format!("override/{name}"), bytes.as_slice()))
                .collect();
            let manifest =
                level_edit::mods::Manifest::of_files(&project.name, MOD_VERSION, &listed);
            std::fs::write(&listed_at, manifest.text())
                .map_err(|error| format!("{}: {error}", listed_at.display()))?;
            let removed = match removed {
                0 => String::new(),
                1 => " It removed 1 file the last export brought.".to_string(),
                count => format!(" It removed {count} files the last export brought."),
            };
            Ok(format!(
                "Exported {} files and the mod's file list into {}.{removed}{clips}",
                written.len(),
                into.display()
            ))
        }
        ExportTo::Level(name) => {
            let folder = level_edit::folder_of(name, |var| std::env::var(var).ok())?;
            level_edit::Project::open(&folder)
                .map_err(|why| format!("No level project {name}: {why}"))?;
            // The same list of files as a mod's, kept in the level project,
            // so the next export removes what this one brings and that one
            // does not. The level project reads no TOML file as a resource.
            let listed_at = folder.join(level_edit::mods::manifest_file(&project.name));
            let removed = remove_left(&folder, &listed_at, &files, "")?;
            let written = model_edit::export::write(&folder, &files)?;
            let listed: Vec<(String, &[u8])> = (files.iter())
                .map(|(name, bytes)| (name.clone(), bytes.as_slice()))
                .collect();
            let manifest =
                level_edit::mods::Manifest::of_files(&project.name, MOD_VERSION, &listed);
            std::fs::write(&listed_at, manifest.text())
                .map_err(|error| format!("{}: {error}", listed_at.display()))?;
            let removed = match removed {
                0 => String::new(),
                1 => " It removed 1 file the last export brought.".to_string(),
                count => format!(" It removed {count} files the last export brought."),
            };
            Ok(format!(
                "Exported {} files into {}.{removed}{clips}",
                written.len(),
                folder.display()
            ))
        }
    }
}

/// The game's animation tables with a row for each clip of the body's own
/// that the game has no clip of that name for (`model_edit::export::clip_rows`):
/// a new clip, such as `wave`, so a script or a conversation line can play it
/// by number. The tables are the ones `target` has from an earlier export,
/// else the game's, of the game the body is for (K1 where nothing says). None
/// for a body with no new clip.
fn clip_tables(
    clips: &model_edit::export::ClipsWritten,
    target: &std::path::Path,
) -> Result<Option<model_edit::export::ClipRows>, String> {
    use asset_odyssey::module::Source;
    use fmt_odyssey::twoda::TwoDa;
    if clips.written.is_empty() {
        return Ok(None);
    }
    let game = match clips.game.as_deref().and_then(Game::from_key) {
        Some(game @ Game::Kotor2) => game,
        _ => Game::Kotor1,
    };
    let discovery = kjk_game::discover();
    let resolver = kjk_game::viewer::resolver(&discovery, game, None)?;
    let source = kjk_game::viewer::ResolverSource(&resolver);
    let table = |name: &str| -> Result<TwoDa, String> {
        let file = target.join(format!("{name}.2da"));
        let bytes = match std::fs::read(&file) {
            Ok(bytes) => bytes,
            Err(_) => source
                .read(name, fmt_odyssey::ResType::TWO_DA)
                .ok_or(format!("{} has no {name}.2da", game.key()))?,
        };
        TwoDa::parse(&bytes).map_err(|error| format!("{name}.2da: {error}"))
    };
    // The game's own names, the ones a clip of the body's own replaces.
    let own = (source.read("animations", fmt_odyssey::ResType::TWO_DA))
        .and_then(|bytes| TwoDa::parse(&bytes).ok())
        .ok_or(format!("{} has no animations.2da", game.key()))?;
    let column = own.column("name");
    let new: Vec<String> = (clips.written.iter())
        .filter(|name| {
            !(0..own.cells.len()).any(|row| {
                column
                    .and_then(|column| own.named(row, column))
                    .is_some_and(|known| known.eq_ignore_ascii_case(name))
            })
        })
        .cloned()
        .collect();
    if new.is_empty() {
        return Ok(None);
    }
    model_edit::export::clip_rows((&table("animations")?, &table("dialoganimations")?), &new)
        .map(Some)
}

/// What an export says of the rows its new clips have, with the numbers a
/// script and a conversation line play each one by.
fn rows_said(rows: Option<&model_edit::export::ClipRows>) -> String {
    let Some(rows) = rows else {
        return String::new();
    };
    let each: Vec<String> = (rows.rows.iter())
        .map(|(name, script, line)| {
            format!("{name} (a script plays it as {script}, a conversation line as {line})")
        })
        .collect();
    format!(
        " It gave the new clips rows in animations.2da and dialoganimations.2da: {}.",
        each.join(", ")
    )
}

/// What an export says of a body's own clips: how many it wrote, and how
/// many it left out because they move the body as its supermodel's do.
/// Nothing for a model with no clips of its own.
fn clips_said(clips: &model_edit::export::ClipsWritten) -> String {
    let count = |count: usize| match count {
        1 => "1 clip".to_string(),
        count => format!("{count} clips"),
    };
    if let Some(why) = &clips.unread
        && !clips.written.is_empty()
    {
        return format!(
            " It wrote all {} of the body's own, because the supermodel's clips could not be              read to leave out the ones that match ({why}).",
            count(clips.written.len())
        );
    }
    match (clips.written.len(), clips.same.len()) {
        (0, 0) => String::new(),
        (written, 0) => format!(" It wrote the body's {} of its own.", count(written)),
        (0, same) => format!(
            " It left out the body's {} of its own, because they move the body as the \
             supermodel's clips of the same names do.",
            count(same)
        ),
        (written, same) => format!(
            " It wrote {} of the body's own. It left out {}, because they move the body as the \
             supermodel's clips of the same names do.",
            count(written),
            count(same)
        ),
    }
}

/// Removes from `into` (a mod's `override/`, or a level project's folder)
/// each file that the manifest at `listed_at` lists and `files` does not
/// hold. The manifest lists each file with `prefix` in front, such as
/// `override/`. How many it removed. Only a file directly in `into` is
/// removed.
fn remove_left(
    into: &std::path::Path,
    listed_at: &std::path::Path,
    files: &[(String, Vec<u8>)],
    prefix: &str,
) -> Result<usize, String> {
    let Ok(text) = std::fs::read_to_string(listed_at) else {
        return Ok(0);
    };
    let last = level_edit::mods::Manifest::from_text(&text)
        .map_err(|why| format!("{}: {why}", listed_at.display()))?;
    let mut removed = 0;
    for (path, _, _) in &last.files {
        let Some(name) = path.strip_prefix(prefix) else {
            continue;
        };
        let kept = files
            .iter()
            .any(|(file, _)| file.eq_ignore_ascii_case(name));
        if kept || name.contains(['/', '\\']) || name.contains("..") {
            continue;
        }
        let file = into.join(name);
        if file.is_file() {
            std::fs::remove_file(&file).map_err(|error| format!("{}: {error}", file.display()))?;
            removed += 1;
        }
    }
    Ok(removed)
}

/// Where the Compare section takes its model from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CompareFrom {
    Game(Game),
    File,
    /// A model project, by its name.
    Project,
}

/// What the catalog's thread sends: one game's models and its textures'
/// names.
type CatalogRead = std::sync::mpsc::Receiver<(Game, Vec<Listed>, Vec<String>)>;

/// Every installed game's models, read on a thread of their own, for the
/// names the Compare field suggests.
#[derive(Default)]
struct Catalog {
    read: Option<std::sync::Mutex<CatalogRead>>,
    models: Vec<(Game, Vec<Listed>)>,
    /// Each KOTOR game's textures, by name: its TPC and TGA files.
    textures: Vec<(Game, Vec<String>)>,
}

impl Catalog {
    fn start() -> Catalog {
        let (send, read) = std::sync::mpsc::channel();
        let started = std::thread::Builder::new()
            .name("model catalog".into())
            .spawn(move || {
                let discovery = kjk_game::discover();
                for game in [Game::Kotor1, Game::Kotor2] {
                    let base = (discovery.get(game))
                        .and_then(|install| vfs::DirIndex::of_install(install).ok())
                        .and_then(|index| {
                            vfs::resolver::Resolver::base(game, &index, TextureQuality::High).ok()
                        });
                    if let Some(base) = base {
                        let mut textures = base.names(fmt_odyssey::ResType::TPC);
                        textures.extend(base.names(fmt_odyssey::ResType::TGA));
                        textures.sort();
                        textures.dedup();
                        if send
                            .send((game, model_list::kotor_shared(&base), textures))
                            .is_err()
                        {
                            return;
                        }
                    }
                }
                if let Ok(stack) = kjk_game::viewer_ja::stack(&discovery) {
                    let files = kjk_game::viewer_ja::Files::new(&stack);
                    // The viewer may have closed; nothing then waits for it.
                    let _ =
                        send.send((Game::JediAcademy, model_list::ja(files.names()), Vec::new()));
                }
            });
        Catalog {
            read: started.ok().map(|_| std::sync::Mutex::new(read)),
            models: Vec::new(),
            textures: Vec::new(),
        }
    }

    fn take(&mut self) {
        let Some(read) = &self.read else { return };
        if let Ok(read) = read.lock() {
            for (game, models, textures) in read.try_iter() {
                self.models.push((game, models));
                self.textures.push((game, textures));
            }
        }
    }

    /// Up to `most` names of KOTOR 1's and KOTOR 2's models, or of their
    /// textures, that hold `search`, each with what to show beside it: the
    /// games that have it and, for a model, its kind and who wears it. A
    /// name that starts with `search` comes first. With `supermodels`, a
    /// model whose name starts with `s_`, as the games' supermodels do,
    /// comes before the others.
    fn kotor_names(
        &self,
        search: &str,
        textures: bool,
        supermodels: bool,
        most: usize,
    ) -> Vec<(String, String)> {
        let search = search.to_ascii_lowercase();
        let short = |game: Game| match game {
            Game::Kotor1 => "K1",
            Game::Kotor2 => "TSL",
            Game::JediAcademy => "JA",
        };
        // Each name found: its games, and its kind and wearers.
        let mut found: BTreeMap<String, (Vec<&str>, String)> = BTreeMap::new();
        if textures {
            for (game, names) in &self.textures {
                for name in names.iter().filter(|name| name.contains(&search)) {
                    found.entry(name.clone()).or_default().0.push(short(*game));
                }
            }
        } else {
            for (game, models) in self
                .models
                .iter()
                .filter(|(game, _)| *game != Game::JediAcademy)
            {
                for model in models {
                    let by_label = model.label.to_ascii_lowercase().contains(&search);
                    if !model.name.contains(&search) && !by_label {
                        continue;
                    }
                    let entry = found.entry(model.name.clone()).or_default();
                    entry.0.push(short(*game));
                    if entry.1.is_empty() {
                        let labels: Vec<&str> = model.label.split_whitespace().take(1).collect();
                        entry.1 = match labels.is_empty() {
                            true => model.kind.single().to_string(),
                            false => format!("{}, {}", model.kind.single(), labels.join(", ")),
                        };
                    }
                }
            }
        }
        let mut names: Vec<(String, (Vec<&str>, String))> = found.into_iter().collect();
        names.sort_by_key(|(name, _)| {
            (
                supermodels && !name.starts_with("s_"),
                !name.starts_with(&search),
                !name.contains(&search),
                name.len(),
                name.clone(),
            )
        });
        (names.into_iter().take(most))
            .map(|(name, (games, about))| {
                let games = games.join(", ");
                let shown = match about.is_empty() {
                    true => games,
                    false => format!("{about}, {games}"),
                };
                (name, shown)
            })
            .collect()
    }

    /// Up to `most` models of `game` whose names hold `search`.
    fn matching(&self, game: Game, search: &str, most: usize) -> Vec<&Listed> {
        self.matching_kind(game, search, None, most)
    }

    /// The models of `game` whose names, or the labels of who wears them
    /// (`Listed::label`), hold `search`, of `kind` where one is given, at
    /// most `most` of them. Those whose names hold it come first.
    fn matching_kind(
        &self,
        game: Game,
        search: &str,
        kind: Option<model_list::Kind>,
        most: usize,
    ) -> Vec<&Listed> {
        let search = search.to_ascii_lowercase();
        let models: Vec<&Listed> = (self.models.iter())
            .filter(|(of, _)| *of == game)
            .flat_map(|(_, models)| models)
            .filter(|model| kind.is_none_or(|kind| model.kind == kind))
            .collect();
        let by_name = models.iter().filter(|model| model.name.contains(&search));
        let by_label = (models.iter()).filter(|model| {
            !model.name.contains(&search) && model.label.to_ascii_lowercase().contains(&search)
        });
        by_name.chain(by_label).take(most).copied().collect()
    }
}

/// The viewer's state.
#[derive(Resource)]
pub struct ModelView {
    /// The Properties tab shown in the panel.
    tab: Tab,
    /// Whether the window that adds a model is open.
    adding: bool,
    /// The Export field last typed in or clicked, whose names are
    /// suggested under it (`export_suggestions`).
    export_suggest: Option<ExportField>,
    /// The last names suggested, for the field, the text and the number of
    /// games the catalog had read, so they are not looked up every frame.
    suggested: Option<(SuggestKey, Vec<(String, String)>)>,
    /// The model opened, then the model it is compared with, if any.
    parts: Vec<Part>,
    layout: Layout,
    /// The facts of everything shown, both models together: the box the
    /// grid and the framing go by.
    shown: Facts,
    orbit: Orbit,
    /// The scene to show in the place of the one shown, after a change of
    /// models or of layout, and the grid to build again for it.
    pending: Option<LoadedScene>,
    grid_stale: bool,
    /// The Transform tab's fields: the scale and the point for the origin
    /// as typed.
    scale_typed: f32,
    origin_typed: [f32; 3],
    /// The Export section's settings as typed, saved in the project when
    /// it exports; where it exports to: a level project when
    /// `export_to_level`, else a mod folder.
    export_typed: ExportSettings,
    export_to_level: bool,
    export_folder: String,
    export_level: String,
    /// The hook's name and point typed in the Hooks part.
    hook_typed: String,
    hook_point_typed: [f32; 3],
    /// The hooks' markers to draw again.
    markers_stale: bool,
    /// The name typed for a new model project.
    project_typed: String,
    /// The Compare field: where from, and the name or the path typed.
    compare_from: CompareFrom,
    compare_name: String,
    message: Option<String>,
    catalog: Catalog,
    /// Whether the pointer is over a panel, or a panel has the keys.
    pointer_on_panel: bool,
    keys_on_panel: bool,
    fonts_set: bool,
    /// The agent link, while it is on (`agent::WindowLink`).
    link: Option<crate::agent::WindowLink>,
    headless: bool,
    /// Back to the picker, asked for this frame.
    to_picker: bool,
    /// The first model's project has changes not saved yet (`save`).
    unsaved: bool,
    /// The project name the top bar's field was last filled with, so it is
    /// filled again when another project is shown.
    name_for: Option<String>,
    /// Leaving asked for while changes are not saved: the question shown
    /// (`unsaved_dialog`) until the user answers.
    leaving: Option<Leaving>,
    /// A model project the user asked to delete, until they confirm or
    /// cancel: its name and folder.
    deleting: Option<(String, std::path::PathBuf)>,
    /// The character that holds the first model in its right hand, read
    /// the first time it is asked for (`held_pose`).
    holder: Option<Holder>,
    /// How the character holds the model, while one does.
    hold: Option<(Grip, Stance)>,
    /// The character as posed for `hold`: each body node in its parent's
    /// space, and the right hand's place in the body's space.
    held: Option<(Vec<(Vec3, Quat)>, Mat4)>,
    /// Each body shown, posed for `hold` while the first model is a body
    /// (`is_posable`): for each part, its first model's nodes in their
    /// parents' space, or none for a part that is no body. Empty while no
    /// body is posed.
    posed: Vec<Option<Vec<(Vec3, Quat)>>>,
    /// A poser for each body shown, by `body_key` (`Holder::with_body`).
    posers: BTreeMap<String, Holder>,
    /// The guns of K1 a posed body holds, read the first time.
    guns: BTreeMap<&'static str, Part>,
    /// Whether the bones of each body shown are drawn (`bones on`).
    show_bones: bool,
    /// Whether the first model's triangles are drawn as a wireframe over it
    /// (`wireframe on`).
    show_wireframe: bool,
    /// The wireframe is to be built again (`wire_lines`).
    wire_stale: bool,
    /// Whether the first model's mesh is being edited (`mesh edit on`):
    /// clicks select its vertices, and the gizmo moves them.
    editing: bool,
    /// The vertices selected for editing, each a mesh of the first model and
    /// a vertex of it.
    selection: std::collections::BTreeSet<(usize, u32)>,
    /// How far around the selection the edits reach, fading out (meters).
    /// 0 for none.
    soft_radius: f32,
    /// A drag of the gizmo on the selection: its move, turn and scale as the
    /// drag has it now. Applied when the drag ends (`end_mesh_drag`).
    mesh_drag: Option<JointFit>,
    /// The first model's mesh was edited since it was last saved.
    mesh_edited: bool,
    /// Where a left drag in the view began, for a box selection, in the
    /// window's logical pixels.
    box_from: Option<Vec2>,
    /// The KOTOR clip each body shown plays, by name (`clip NAME`), while
    /// one does.
    clip: Option<String>,
    /// Whether the clip, or a posed body's motion, runs (`clip play`), or
    /// stands at `clip_time`.
    clip_playing: bool,
    /// Each posed body's motion over time (`Holder::motion`): the scene's
    /// model it moves (`SceneModel::index`) and its frames, each node in
    /// its parent's space, `held_pose::FRAME_MS` apart.
    motion: Vec<(usize, Frames)>,
    /// The frames of each posed part, by its place in `parts`, until the
    /// scene is composed and they are matched to its models.
    motion_frames: Vec<Option<Frames>>,
    /// Where the clip is (seconds from its start).
    clip_time: f32,
    /// Each body's clips, by `body_key`, read the first time
    /// (`kjk_game::viewer::chain_clips`).
    clips: BTreeMap<String, Vec<std::sync::Arc<asset_odyssey::anim::AnimationIr>>>,
    /// The bones of each body shown, as it is shown now (`bones_of`).
    bones: Vec<Bones>,
    /// What the next click on the model sets, while the viewer waits for
    /// one.
    picking: Option<Picked>,
    /// The camera as of the last frame, and the window's scale factor: a
    /// pick's ray is cast from them (`pick_at`).
    camera: Option<(Camera, GlobalTransform)>,
    scale_factor: f32,
    /// Where the cursor was when the left button went down, to tell a
    /// click from a drag.
    pressed_at: Option<Vec2>,
    /// The gizmo on the model from a file: the tool it shows (none while it
    /// is off), the modes it was made for, whether it snaps, and the drag
    /// going on.
    gizmo: Gizmo,
    gizmo_tool: Option<GizmoTool>,
    gizmo_modes: Option<EnumSet<GizmoMode>>,
    snapping: bool,
    drag: Option<Drag>,
    /// The gizmo has the pointer: the camera does not turn, and no pick is
    /// made.
    gizmo_busy: bool,
    /// What each change left behind, the latest last (`undo`).
    undo: Vec<Undo>,
    /// The joint of the first model's bones picked for fitting by hand
    /// (`joint NAME`), which the gizmo then moves.
    joint: Option<String>,
    /// A drag of the gizmo on the picked joint: the joint's fit as the drag
    /// has it now. It is saved when the drag ends (`end_joint_drag`).
    joint_drag: Option<JointFit>,
    /// Where the left button was pressed, for a click on a joint
    /// (`joint_clicks`).
    joint_pressed: Option<Vec2>,
    /// The more names the Export section's field holds, as typed.
    also_typed: String,
    /// The folder the FBX section writes into, as typed. Empty for the
    /// default (`ModelView::fbx_folder`).
    fbx_typed: String,
    /// Whether an FBX export of a KOTOR body writes its clips as
    /// animations, for Blender (`fbx clips on|off`).
    fbx_clips: bool,
    /// Blender's program as typed. Empty for the one found
    /// (`model_edit::blender::find`).
    blender_typed: String,
    /// The FBX file Blender was opened with, watched for Blender's saves.
    watch: Option<Watch>,
    /// The command line the viewer last started Blender with.
    blender_started: Vec<String>,
    /// The part of the window the panel leaves free, in physical pixels:
    /// the camera's view is centered on it (`fit_viewport`). None until the
    /// panel is first drawn, and in a run without a window.
    free: Option<URect>,
    /// An export running on a thread of its own: what it will say when it
    /// is done (`export_done`).
    exporting: Option<std::sync::Mutex<std::sync::mpsc::Receiver<Result<String, String>>>>,
    /// The model project being rigged in the background, which is read
    /// again when the rig is done (`rig_command`).
    rigging: Option<(String, Option<String>)>,
    /// The Rig section's KOTOR body, and its game.
    rig_typed: String,
    rig_game: Game,
    /// The Rig section's head for a body with a separate head model, empty
    /// for none, and whether the model's own head becomes a head model.
    rig_head_typed: String,
    rig_head_new: bool,
}

/// A body's motion: its frames, each node in its parent's space.
type Frames = Vec<Vec<(Vec3, Quat)>>;

/// Where the viewer goes once the question about changes not saved is
/// answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Leaving {
    ToPicker,
    Quit,
}

/// What the Export suggestions were found for: the field, the text typed,
/// and how many games' lists the catalog held.
type SuggestKey = (ExportField, String, usize);

/// A field of the Export part that suggests names as it is typed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ExportField {
    Model,
    Texture,
    Supermodel,
    Also,
}

/// A tab of the panel's Properties, each for one kind of work on the first
/// model.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tab {
    /// The model's size, counts, file and textures.
    Model,
    /// Its scale, turn, origin and hooks.
    Transform,
    /// Editing its vertices and triangles.
    Mesh,
    /// Binding it to a KOTOR skeleton.
    Rig,
    /// Writing it as FBX or as a mod.
    Export,
}

impl Tab {
    const ALL: [Tab; 5] = [Tab::Model, Tab::Transform, Tab::Mesh, Tab::Rig, Tab::Export];

    fn label(self) -> &'static str {
        match self {
            Tab::Model => "Model",
            Tab::Transform => "Transform",
            Tab::Mesh => "Mesh",
            Tab::Rig => "Rig",
            Tab::Export => "Export",
        }
    }

    fn word(self) -> &'static str {
        match self {
            Tab::Model => "model",
            Tab::Transform => "transform",
            Tab::Mesh => "mesh",
            Tab::Rig => "rig",
            Tab::Export => "export",
        }
    }
}

/// A mesh's vertices, normals and triangles, kept for `undo`.
type MeshCopy = (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<u32>);

/// What a change left behind, for `undo`: the model's adjustment before it,
/// or the project's joint fits before it.
#[derive(Debug, Clone)]
enum Undo {
    Adjust(Adjust),
    Fits(Vec<JointFit>),
    /// The first model's meshes before an edit: each mesh's vertices,
    /// normals and triangles.
    Mesh(Vec<MeshCopy>),
}

/// The gizmo's tools, as the level editor's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GizmoTool {
    Move,
    Rotate,
    Scale,
}

impl GizmoTool {
    /// The word for it in the `gizmo` command and in `dump`.
    fn word(tool: Option<GizmoTool>) -> &'static str {
        match tool {
            None => "off",
            Some(GizmoTool::Move) => "move",
            Some(GizmoTool::Rotate) => "rotate",
            Some(GizmoTool::Scale) => "scale",
        }
    }

    /// The gizmo's handles: arrows and planes to move, a ring about each
    /// axis to turn, and one handle to scale evenly.
    fn modes(self) -> EnumSet<GizmoMode> {
        use transform_gizmo_egui::config::GizmoModeKind;
        match self {
            GizmoTool::Move => GizmoMode::all_from_kind(GizmoModeKind::Translate),
            GizmoTool::Rotate => GizmoMode::RotateX | GizmoMode::RotateY | GizmoMode::RotateZ,
            GizmoTool::Scale => EnumSet::only(GizmoMode::ScaleUniform),
        }
    }
}

/// An FBX file opened in Blender, watched for Blender's saves over it
/// (`watch_blender`): its size and the time it last changed as last seen,
/// as seen the check before (a save is taken once two checks agree, so a
/// file still being written is not read), and whether Blender has saved it
/// since it was opened or last imported.
#[derive(Debug, Clone)]
struct Watch {
    file: std::path::PathBuf,
    /// The model the file was written from (`Part::identity`), which alone
    /// takes Blender's saves.
    of: String,
    seen: Option<(std::time::SystemTime, u64)>,
    before: Option<(std::time::SystemTime, u64)>,
    changed: bool,
    checked: f64,
}

/// A drag of the gizmo: the adjustment when it began, and the model as the
/// drag has it now: moved by `offset` (in the space it is shown in at its
/// own origin), then turned and scaled as `now` says about the origin it had
/// when the drag began. Only the model's place in the scene follows the
/// drag (`drag_model`). The adjustment is set when the drag ends
/// (`ModelView::end_drag`).
#[derive(Debug, Clone, Copy)]
struct Drag {
    start: Adjust,
    offset: Vec3,
    now: Adjust,
}

/// What a point picked on the model sets.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Picked {
    Origin,
    Hook(String),
}

impl Picked {
    /// The words for it in the `pick` command and in `dump`.
    fn words(&self) -> String {
        match self {
            Picked::Origin => "origin".to_string(),
            Picked::Hook(name) => format!("hook {name}"),
        }
    }
}

/// `name` of `game` read into a viewer and its first scene. `level` names
/// the KOTOR level whose archives hold the model, for a model of one level
/// only.
pub fn open(
    game: &str,
    name: &str,
    level: Option<&str>,
) -> Result<(ModelView, LoadedScene), String> {
    let part = Part::open(game, name, level)?;
    let compare_from = match part.from {
        From::Game(game) => CompareFrom::Game(game),
        From::File { .. } => CompareFrom::Game(Game::Kotor1),
    };
    let mut view = ModelView {
        parts: vec![part],
        layout: Layout::SideBySide,
        shown: Facts::default(),
        orbit: Facts::default().framing(),
        pending: None,
        grid_stale: true,
        scale_typed: 1.0,
        origin_typed: [0.0; 3],
        project_typed: String::new(),
        hook_typed: "bullethook".to_string(),
        export_typed: ExportSettings::default(),
        export_to_level: false,
        export_folder: String::new(),
        export_level: String::new(),
        hook_point_typed: [0.0; 3],
        markers_stale: true,
        compare_from,
        compare_name: String::new(),
        message: None,
        catalog: Catalog::default(),
        pointer_on_panel: false,
        keys_on_panel: false,
        fonts_set: false,
        link: None,
        headless: false,
        to_picker: false,
        unsaved: false,
        name_for: None,
        leaving: None,
        deleting: None,
        holder: None,
        hold: None,
        held: None,
        posed: Vec::new(),
        posers: BTreeMap::new(),
        guns: BTreeMap::new(),
        show_bones: false,
        show_wireframe: false,
        wire_stale: true,
        editing: false,
        selection: std::collections::BTreeSet::new(),
        soft_radius: 0.0,
        mesh_drag: None,
        mesh_edited: false,
        box_from: None,
        clip: None,
        clip_playing: false,
        motion: Vec::new(),
        motion_frames: Vec::new(),
        clip_time: 0.0,
        clips: BTreeMap::new(),
        bones: Vec::new(),
        picking: None,
        camera: None,
        scale_factor: 1.0,
        pressed_at: None,
        gizmo: Gizmo::default(),
        gizmo_tool: None,
        gizmo_modes: None,
        snapping: false,
        drag: None,
        gizmo_busy: false,
        undo: Vec::new(),
        joint: None,
        joint_drag: None,
        joint_pressed: None,
        also_typed: String::new(),
        fbx_typed: String::new(),
        fbx_clips: false,
        blender_typed: String::new(),
        watch: None,
        blender_started: Vec::new(),
        free: None,
        exporting: None,
        rigging: None,
        rig_typed: "n_sithsoldier".to_string(),
        rig_game: Game::Kotor1,
        rig_head_typed: String::new(),
        rig_head_new: false,
        tab: Tab::Model,
        adding: false,
        export_suggest: None,
        suggested: None,
    };
    if let Some(at) = view.adjustable() {
        view.scale_typed = view.parts[at].adjust.scale;
    }
    view.load_export();
    if let Err(why) = view.read_clips() {
        view.message = Some(format!("Failed to read the clips: {why}"));
    }
    let scene = view.compose();
    view.bones = bones_of(&scene);
    view.shown = Facts::of(&scene);
    view.orbit = view.shown.framing();
    Ok((view, scene))
}

impl ModelView {
    /// Where the model at `at` in `parts` stands: the first at the origin,
    /// each other one in a row along X, beside the one before it with a
    /// gap, or all at the origin (`Layout::Overlay`).
    fn shift(&self, at: usize) -> Vec3 {
        if let Some(body) = self.hung_body(at) {
            return self.shift(body) + self.headhook_world(body).w_axis.truncate();
        }
        if at == 0 || self.layout == Layout::Overlay || at >= self.parts.len() {
            return Vec3::ZERO;
        }
        // The models in the row: every one up to `at` that hangs on none.
        let row: Vec<&Part> = (self.parts[..=at].iter().enumerate())
            .filter(|(index, _)| self.hung_body(*index).is_none())
            .map(|(_, part)| part)
            .collect();
        let mut x = 0.0;
        for pair in row.windows(2) {
            let [before, part] = pair else {
                continue;
            };
            let widest = before.facts.size().x.max(part.facts.size().x);
            let gap = (widest * SIDE_GAP).max(MIN_SIDE_GAP);
            x += before.facts.max.x - part.facts.min.x + gap;
        }
        Vec3::new(x, 0.0, 0.0)
    }

    /// The body the model at `at` hangs on, while it hangs on one that is
    /// shown and has a `headhook`.
    fn hung_body(&self, at: usize) -> Option<usize> {
        let body = self.parts.get(at)?.hung_on?;
        (body != at && self.headhook_of(body).is_some()).then_some(body)
    }

    /// The `headhook` node of the body at `at`, if it has one.
    fn headhook_of(&self, at: usize) -> Option<usize> {
        let placed = self.parts.get(at)?.scene.models.first()?;
        placed.ir.node_index(asset_odyssey::hooks::HEAD_HOOK)
    }

    /// Where the body at `at` has its `headhook` at rest, in its own space.
    fn headhook_world(&self, at: usize) -> Mat4 {
        let node = self.headhook_of(at);
        (self.parts.get(at))
            .and_then(|part| part.scene.models.first())
            .zip(node)
            .map_or(Mat4::IDENTITY, |(placed, node)| {
                to_mat4(&placed.ir.nodes[node].world)
            })
    }

    /// The order the parts are composed in: each in its place, but a model
    /// that hangs on a body after the body, so the scene spawns the body's
    /// nodes before the model hangs on one of them.
    fn compose_order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.parts.len())
            .filter(|&at| self.hung_body(at).is_none())
            .collect();
        for at in 0..self.parts.len() {
            if let Some(body) = self.hung_body(at) {
                let after = order
                    .iter()
                    .position(|&known| known == body)
                    .map_or(order.len(), |i| i + 1);
                order.insert(after, at);
            }
        }
        order
    }

    /// The model shown that `word` names: its number in the list of models
    /// shown (1 for the first), else the last of that name.
    fn find_part(&self, word: &str) -> Result<usize, String> {
        if let Ok(number) = word.parse::<usize>() {
            return (1..=self.parts.len())
                .contains(&number)
                .then(|| number - 1)
                .ok_or(format!("No model is number {number}."));
        }
        (self.parts.iter().enumerate())
            .rfind(|(_, part)| {
                part.short().eq_ignore_ascii_case(word) || part.name.eq_ignore_ascii_case(word)
            })
            .map(|(at, _)| at)
            .ok_or(format!("No model shown is named {word}."))
    }

    /// The `hang` command: `hang MODEL on BODY` hangs the model at the
    /// body's `headhook`, as the game hangs a head, and `unhang MODEL`
    /// stands it on its own again. Each names a model shown by its number in
    /// the list (1 for the first), or by its name, the last of that name.
    fn hang_command(&mut self, words: &[&str]) -> Result<(), String> {
        let find = |name: &str| self.find_part(name);
        match words {
            [model, "on", body] => {
                let (model, body) = (find(model)?, find(body)?);
                if model == body {
                    return Err("A model cannot hang on itself.".into());
                }
                if self.headhook_of(body).is_none() {
                    return Err(format!(
                        "{} has no headhook, so no head hangs on it.",
                        self.parts[body].short()
                    ));
                }
                if self.hung_body(body).is_some() {
                    return Err(format!(
                        "{} hangs on a body itself.",
                        self.parts[body].short()
                    ));
                }
                // Whatever hangs on the model stands on its own again.
                for part in &mut self.parts {
                    if part.hung_on == Some(model) {
                        part.hung_on = None;
                    }
                }
                self.parts[model].hung_on = Some(body);
            }
            [model] => {
                let model = find(model)?;
                self.parts[model].hung_on = None;
            }
            _ => return Err("hang: give MODEL on BODY".into()),
        }
        self.message = None;
        self.recompose();
        Ok(())
    }

    /// One scene of every model shown, each where `shift` stands it. A
    /// texture of the second model whose name the first model uses too, from
    /// another game or another file, is renamed, so KOTOR 1's and KOTOR 2's
    /// textures of one name both show.
    fn compose(&self) -> LoadedScene {
        if let Some(scene) = self.compose_held() {
            return scene;
        }
        let names: Vec<&str> = self.parts.iter().map(|part| part.name.as_str()).collect();
        let mut scene = LoadedScene {
            name: names.join(" + "),
            ..LoadedScene::default()
        };
        let mut owners: BTreeMap<String, String> = BTreeMap::new();
        let mut firsts: Vec<Option<usize>> = vec![None; self.parts.len()];
        for at in self.compose_order() {
            let part = &self.parts[at];
            let shift = self.shift(at);
            let first_model = scene.models.len();
            firsts[at] = Some(first_model);
            let mut renamed: BTreeMap<String, String> = BTreeMap::new();
            for (name, texture) in &part.scene.textures {
                let owner = format!("{}:{}", part.key(), part.name);
                let key = match owners.get(name) {
                    Some(other) if *other != owner => {
                        let key = format!("{}{at}:{name}", part.key());
                        renamed.insert(name.clone(), key.clone());
                        key
                    }
                    _ => name.clone(),
                };
                owners.entry(key.clone()).or_insert(owner);
                scene.textures.entry(key).or_insert_with(|| texture.clone());
            }
            let rename = |name: &mut Option<String>| {
                if let Some(new) = name.as_ref().and_then(|name| renamed.get(name)) {
                    *name = Some(new.clone());
                }
            };
            for placed in &part.scene.models {
                let mut placed = placed.clone();
                placed.offset = (Vec3::from_array(placed.offset) + shift).to_array();
                placed.hook = placed.hook.map(|(model, node)| (model + first_model, node));
                for mesh in &mut placed.ir.meshes {
                    rename(&mut mesh.texture);
                    rename(&mut mesh.lightmap);
                }
                scene.models.push(placed);
            }
            if let Some(clip) = self.clip_of(at) {
                scene.models[first_model].clip = Some(clip);
            }
            if let Some(Some(locals)) = self.posed.get(at) {
                let body = &mut scene.models[first_model];
                for (node, (place, turn)) in body.ir.nodes.iter_mut().zip(locals) {
                    node.translation = place.to_array();
                    node.rotation = turn.to_array();
                }
                let hand = body.ir.node_index(asset_odyssey::hooks::HANDS[0]);
                let gun = (self.hold).and_then(|(grip, _)| self.guns.get(gun_name(grip)));
                if let (Some(hand), Some(gun)) = (hand, gun) {
                    for placed in &gun.scene.models {
                        let mut placed = placed.clone();
                        placed.offset = [0.0; 3];
                        placed.hook = Some((first_model, hand));
                        placed.hook_local = placed.attach.take();
                        scene.models.push(placed);
                    }
                    for (name, texture) in &gun.scene.textures {
                        (scene.textures.entry(name.clone())).or_insert_with(|| texture.clone());
                    }
                }
            }
            scene.blades.extend(part.scene.blades.iter().map(|blade| {
                let mut blade = blade.clone();
                blade.model += first_model;
                blade
            }));
            scene.missing.extend(part.scene.missing.iter().cloned());
            scene.ambient = part.scene.ambient;
        }
        // Each hung model at its body's headhook, as the game hangs a head:
        // under the body's node, so it follows the body's pose, and with
        // the body's clip on its own neck and face.
        for at in 0..self.parts.len() {
            let (Some(body), Some(head_first)) = (self.hung_body(at), firsts[at]) else {
                continue;
            };
            let (Some(body_first), Some(node)) = (firsts[body], self.headhook_of(body)) else {
                continue;
            };
            let rest = Mat4::from_translation(self.shift(body)) * self.headhook_world(body);
            let clip = self.clip_of(body);
            let count = self.parts[at].scene.models.len();
            for placed in &mut scene.models[head_first..head_first + count] {
                if placed.hook.is_some() {
                    continue;
                }
                let own = placed.attach.as_ref().map_or(Mat4::IDENTITY, to_mat4);
                placed.hook = Some((body_first, node));
                placed.hook_local = (own != Mat4::IDENTITY).then(|| game_matrix(own));
                placed.offset = [0.0; 3];
                placed.attach = Some(game_matrix(rest * own));
                if clip.is_some() {
                    placed.clip = clip.clone();
                }
            }
        }
        scene
    }

    /// Reads `name` of `game` and shows it with the models shown, after the
    /// last of them, up to `MOST_MODELS` in all. A model that does not read
    /// leaves what is shown as it was, and the panel says why.
    fn compare(&mut self, key: &str, name: &str, level: Option<&str>) -> Result<(), String> {
        if self.parts.len() >= MOST_MODELS {
            let why = format!(
                "The viewer shows at most {MOST_MODELS} models. Remove one to add another."
            );
            self.message = Some(why.clone());
            return Err(why);
        }
        match Part::open(key, name, level) {
            Ok(part) => {
                self.parts.push(part);
                self.message = None;
                self.recompose();
                Ok(())
            }
            Err(why) => {
                let why = format!("Failed to load: {why}");
                self.message = Some(why.clone());
                Err(why)
            }
        }
    }

    /// The models composed into a new scene, which `rebuild` shows, and
    /// the camera framing them. The camera is framed now, so a command that
    /// moves it after this one in the same turn keeps its place.
    fn recompose(&mut self) {
        self.markers_stale = true;
        if let Err(why) = self.read_clips() {
            self.message = Some(format!("Failed to read the clips: {why}"));
        }
        if let Err(why) = self.pose_held() {
            self.message = Some(format!("Failed to pose the character: {why}"));
            self.hold = None;
            self.held = None;
        }
        let scene = self.compose();
        self.bones = bones_of(&scene);
        self.wire_stale = true;
        self.motion = self.motion_targets(&scene);
        self.shown = Facts::of(&scene);
        self.orbit = self.framing();
        self.pending = Some(scene);
    }

    /// Each posed part's frames matched to the model of `scene` it moves:
    /// the first model of that part's name that hangs from no other.
    fn motion_targets(&self, scene: &LoadedScene) -> Vec<(usize, Frames)> {
        let mut taken = Vec::new();
        let mut targets = Vec::new();
        for (at, frames) in self.motion_frames.iter().enumerate() {
            let (Some(frames), Some(part)) = (frames, self.parts.get(at)) else {
                continue;
            };
            let Some(name) = part.scene.models.first().map(|placed| &placed.ir.name) else {
                continue;
            };
            let found = (scene.models.iter().enumerate()).position(|(index, placed)| {
                placed.hook.is_none() && placed.ir.name == *name && !taken.contains(&index)
            });
            if let Some(index) = found {
                taken.push(index);
                targets.push((index, frames.clone()));
            }
        }
        targets
    }

    /// How long the clip, or the posed bodies' motion, runs before it
    /// starts again (seconds). None while neither runs.
    fn motion_length(&self) -> Option<f32> {
        if self.clip.is_some() {
            return self.clip_length();
        }
        let frames = self.motion.iter().map(|(_, frames)| frames.len()).max()?;
        Some(frames as f32 * kjk_game::held_pose::FRAME_MS as f32 / 1000.0)
    }

    /// The point of the model from a file that a ray through the view hits,
    /// as the model is shown at its own origin (as `origin X Y Z` and
    /// `hook NAME X Y Z` take a point). The ray is in game space. The point
    /// is halfway between where the ray first enters the model and where it
    /// next leaves it, so a click on a handle seen from the side picks the
    /// middle of the handle. Where the ray leaves nowhere, the point is
    /// where it enters.
    fn pick_point(&self, (from, way): (Vec3, Vec3)) -> Result<Vec3, String> {
        let at = self
            .adjustable()
            .ok_or("only a model from a file can be picked on")?;
        if !self.posed.is_empty() {
            return Err("a posed body cannot be picked on: set the pose to Off first".into());
        }
        let part = &self.parts[at];
        // From the scene's space to the space the model is shown in at its
        // own origin.
        let to_part = match &self.held {
            Some(_) if at != 0 => return Err("the model is not shown".into()),
            Some((_, hand)) => hand.inverse(),
            None => self.part_frame(at).inverse(),
        };
        let (from, way) = (
            to_part.transform_point3(from),
            to_part.transform_vector3(way).normalize_or_zero(),
        );
        let mut hits: Vec<f32> = Vec::new();
        for placed in &part.scene.models {
            for mesh in &placed.ir.meshes {
                let world = placement(placed) * to_mat4(&placed.ir.nodes[mesh.node].world);
                let points: Vec<Vec3> = (mesh.positions.iter())
                    .map(|point| world.transform_point3(Vec3::from_array(*point)))
                    .collect();
                for &[a, b, c] in mesh.indices.as_chunks::<3>().0 {
                    let corners = [a, b, c].map(|i| points.get(i as usize).copied());
                    if let [Some(a), Some(b), Some(c)] = corners
                        && let Some(distance) = ray_hits((from, way), [a, b, c])
                    {
                        hits.push(distance);
                    }
                }
            }
        }
        hits.sort_by(f32::total_cmp);
        let first = *hits.first().ok_or("the click missed the model")?;
        let leaves = hits
            .iter()
            .copied()
            .find(|&distance| distance > first + SAME_HIT);
        let distance = leaves.map_or(first, |leaves| (first + leaves) / 2.0);
        Ok(from + way * distance)
    }

    /// `picked` set at the point of the model under the window's point
    /// `cursor` (logical pixels). What to say when it is set.
    fn pick_at(&mut self, picked: &Picked, cursor: Vec2) -> Result<String, String> {
        let (camera, eye) = self.camera.as_ref().ok_or("the view has no camera yet")?;
        let ray = camera
            .viewport_to_world(eye, cursor - viewport_corner(camera))
            .map_err(|why| format!("no ray through that point: {why:?}"))?;
        let to_game = game_to_bevy().inverse();
        let point = self.pick_point((to_game * ray.origin, to_game * *ray.direction))?;
        let [x, y, z] = point
            .to_array()
            .map(|value| (value * 1000.0).round() / 1000.0);
        match picked {
            Picked::Origin => {
                self.adjust(|part, _| Ok(part.adjust.with_origin_at(point)))?;
                Ok(format!("Origin set at the point picked ({x}, {y}, {z} m)."))
            }
            Picked::Hook(name) => {
                self.set_hook(name, Some(point))?;
                Ok(format!("Hook {name} set at {x}, {y}, {z} m."))
            }
        }
    }

    /// The `pick` command. `pick origin` or `pick hook NAME` waits for a
    /// click on the model. With two numbers after it, the pixel of
    /// `view.png` across and down, it picks that point at once. `pick off`
    /// stops waiting.
    fn pick_command(&mut self, words: &[&str]) -> Result<Option<String>, String> {
        let (picked, rest) = match words {
            ["off"] => {
                self.picking = None;
                return Ok(None);
            }
            ["origin", rest @ ..] => (Picked::Origin, rest),
            ["hook", name, rest @ ..] => {
                if let Some(problem) = model_edit::project::hook_problem(name) {
                    return Err(format!("Invalid hook name {name:?}: {problem}."));
                }
                (Picked::Hook(name.to_string()), rest)
            }
            _ => return Err("pick: give origin, hook NAME or off".into()),
        };
        self.adjustable()
            .ok_or("only a model from a file can be picked on, and none is shown")?;
        match rest {
            [] => {
                self.picking = Some(picked);
                Ok(None)
            }
            [across, down] => {
                let number = |word: &str| {
                    (word.parse::<f32>().ok())
                        .filter(|value| value.is_finite())
                        .ok_or(format!("{word} is not a number"))
                };
                // view.png is in the window's physical pixels.
                let cursor = Vec2::new(number(across)?, number(down)?) / self.scale_factor;
                let said = self.pick_at(&picked, cursor)?;
                self.message = Some(said.clone());
                Ok(Some(said))
            }
            _ => Err("pick: give the pixel across and down, or nothing".into()),
        }
    }

    /// The camera framing everything shown. While a character holds the
    /// model, the camera turns around the hand that holds it, `HELD_DISTANCE`
    /// away.
    fn framing(&self) -> Orbit {
        let mut orbit = self.shown.framing();
        if let Some((_, hand)) = &self.held {
            orbit.target = hand.w_axis.truncate();
            orbit.distance = HELD_DISTANCE;
        }
        orbit
    }

    /// The same as `recompose`, but the camera keeps its angles and its
    /// distance. While a character holds the model, the camera follows the
    /// hand that holds it. Otherwise it stays where it is.
    fn recompose_in_place(&mut self) {
        let orbit = self.orbit;
        self.recompose();
        let target = match &self.held {
            Some(_) => self.orbit.target,
            None => orbit.target,
        };
        self.orbit = Orbit { target, ..orbit };
    }

    /// Each compared model of a game, its origin where it is shown and the
    /// word for it: `grip` for a KOTOR weapon, whose origin is its grip,
    /// and `origin` for any other. None while a character holds the first
    /// model, which hides the compared one.
    fn compared_origins(&self) -> Vec<(String, Vec3)> {
        if self.held.is_some() {
            return Vec::new();
        }
        (self.parts.iter().enumerate().skip(1))
            .filter(|(_, part)| matches!(part.from, From::Game(_)))
            .map(|(at, part)| {
                let weapon = matches!(part.from, From::Game(Game::Kotor1 | Game::Kotor2))
                    && part.name.to_ascii_lowercase().starts_with("w_");
                let word = if weapon { "grip" } else { "origin" };
                (format!("{word} of {}", part.shown()), self.shift(at))
            })
            .collect()
    }

    /// The model the Transform tab and the gizmo fit: the first model, the
    /// active one, while it is from a file. None for a game's model.
    fn adjustable(&self) -> Option<usize> {
        (self.parts.first())
            .filter(|part| matches!(part.from, From::File { .. }))
            .map(|_| 0)
    }

    /// The model from a file adjusted by `change`, which takes the model and
    /// the other model shown, if any, and gives the new adjustment.
    fn adjust(
        &mut self,
        change: impl FnOnce(&Part, Option<&Part>) -> Result<Adjust, String>,
    ) -> Result<(), String> {
        let at = self
            .adjustable()
            .ok_or("Only a model from a file can be adjusted. Make one the active model first (active NUMBER).")?;
        let other = (self.parts.iter().enumerate())
            .find(|(index, _)| *index != at)
            .map(|(_, part)| part);
        let adjust = change(&self.parts[at], other)?;
        let was = self.parts[at].adjust;
        // A small move of the origin keeps the camera where it is, so the
        // nudges can be watched from one place.
        let nudged = adjust.scale == was.scale
            && adjust.turn == was.turn
            && (adjust.origin - was.origin).length() * adjust.scale <= KEEP_CAMERA_BELOW;
        self.set_adjustment(at, adjust, (nudged, true))
    }

    /// The model at `at` shown with `adjust`, which its project keeps. With
    /// `keep_camera` the camera keeps its angles and distance
    /// (`recompose_in_place`). With `remember` the adjustment it had is kept
    /// for `undo`.
    fn set_adjustment(
        &mut self,
        at: usize,
        adjust: Adjust,
        (keep_camera, remember): (bool, bool),
    ) -> Result<(), String> {
        let was = self.parts[at].adjust;
        if remember && was != adjust {
            self.remember(Undo::Adjust(was));
        }
        let part = &mut self.parts[at];
        part.set_adjust(adjust);
        let saved: Result<(), String> = match &mut part.project {
            Some(project) => {
                project.adjust = adjust.to_saved();
                self.unsaved = true;
                Ok(())
            }
            None => Ok(()),
        };
        self.scale_typed = adjust.scale;
        if keep_camera {
            self.recompose_in_place();
        } else {
            self.recompose();
        }
        saved.map_err(|why| format!("Failed to save project: {why}"))
    }

    /// The model from a file shown with the adjustment it had before the
    /// last change of its scale, turn or origin. The camera stays where it
    /// is.
    fn undo(&mut self) -> Result<(), String> {
        let at = (self.adjustable()).ok_or("Only a model from a file can be adjusted. Make one the active model first (active NUMBER).")?;
        let was = self.undo.pop().ok_or("Nothing to undo.")?;
        self.drag = None;
        self.joint_drag = None;
        match was {
            Undo::Adjust(was) => self.set_adjustment(at, was, (true, false)),
            Undo::Fits(was) => {
                let project = (self.parts[at].project.as_mut()).ok_or("no model project")?;
                project.fits = was;
                self.unsaved = true;
                Ok(())
            }
            Undo::Mesh(was) => {
                self.restore_meshes(was);
                Ok(())
            }
        }
    }

    /// `undo` keeps what a change left behind, at most `UNDO_MOST` of them.
    fn remember(&mut self, was: Undo) {
        self.undo.push(was);
        if self.undo.len() > UNDO_MOST {
            self.undo.remove(0);
        }
    }

    /// The joint fits the first model's bones are shown with: its
    /// project's, with a drag of the gizmo on a joint in the place of that
    /// joint's fit. None while a body is posed, which shows the pose.
    fn shown_fits(&self) -> Vec<JointFit> {
        if !self.posed.is_empty() {
            return Vec::new();
        }
        let mut fits = (self.parts.first())
            .and_then(|part| part.project.as_ref())
            .map_or_else(Vec::new, |project| project.fits.clone());
        if let Some(now) = &self.joint_drag {
            replace_fit(&mut fits, now.clone());
        }
        fits
    }

    /// The first model's bones, while it has a skin.
    fn first_bones(&self) -> Option<&Bones> {
        self.bones.iter().find(|bones| bones.first)
    }

    /// `joint`'s fit as the project keeps it, or none.
    fn fit_of(&self, joint: &str) -> JointFit {
        (self.parts.first())
            .and_then(|part| part.project.as_ref())
            .and_then(|project| {
                (project.fits.iter()).find(|fit| fit.joint.eq_ignore_ascii_case(joint))
            })
            .cloned()
            .unwrap_or_else(|| JointFit::new(joint))
    }

    /// The project's fit of a joint set to `fit`, and saved. The fits it had
    /// are kept for `undo`.
    fn set_fit(&mut self, fit: JointFit) -> Result<(), String> {
        let project = (self.parts.first_mut())
            .and_then(|part| part.project.as_mut())
            .ok_or("Only a model project's joints can be fitted. Create a project first.")?;
        let was = project.fits.clone();
        replace_fit(&mut project.fits, fit);
        if project.fits == was {
            return Ok(());
        }
        self.unsaved = true;
        self.remember(Undo::Fits(was));
        Ok(())
    }

    /// The gizmo's drag of the picked joint ended: its fit saved.
    fn end_joint_drag(&mut self) {
        if let Some(fit) = self.joint_drag.take()
            && let Err(why) = self.set_fit(fit)
        {
            self.message = Some(why);
        }
    }

    /// The `joint` command, for fitting the first model's skeleton by hand
    /// before a rig: `joint NAME` picks a joint for the gizmo, `joint off`
    /// lets go of it, `joint NAME turn x|y|z DEGREES`, `joint NAME move X Y
    /// Z` (meters) and `joint NAME scale FACTOR` fit it, and `joint NAME
    /// reset` takes its fit away. `joint reset` takes every fit away. A
    /// joint carries every joint under it. What to say, if anything.
    fn joint_command(&mut self, words: &[&str]) -> Result<Option<String>, String> {
        let number = |word: &str| {
            (word.parse::<f32>().ok())
                .filter(|value| value.is_finite())
                .ok_or(format!("{word} is not a number"))
        };
        if let ["off"] = words {
            self.joint = None;
            self.joint_drag = None;
            return Ok(None);
        }
        if let ["reset"] = words {
            let project = (self.parts.first_mut())
                .and_then(|part| part.project.as_mut())
                .ok_or("Only a model project's joints can be fitted. Create a project first.")?;
            let was = std::mem::take(&mut project.fits);
            if !was.is_empty() {
                self.unsaved = true;
                self.remember(Undo::Fits(was));
            }
            return Ok(Some(
                "Every joint stands where the skeleton has it again.".into(),
            ));
        }
        let [name, rest @ ..] = words else {
            return Err("joint: give a joint's name, off or reset".into());
        };
        let bones = self.first_bones().ok_or("The first model has no bones.")?;
        let joint = (bones.joints.iter())
            .map(|&(node, _)| bones.nodes[node].name.clone())
            .find(|known| known.eq_ignore_ascii_case(name))
            .ok_or(format!("{name} is no bone of the first model."))?;
        let mut fit = self.fit_of(&joint);
        match rest {
            [] => {
                self.joint = Some(joint.clone());
                self.joint_drag = None;
                return Ok(Some(format!(
                    "Joint {joint} is picked. Turn, move or scale it with the gizmo."
                )));
            }
            ["turn", axis, degrees] => {
                let axis = match *axis {
                    "x" => Vec3::X,
                    "y" => Vec3::Y,
                    "z" => Vec3::Z,
                    other => return Err(format!("joint turn: {other} is not x, y or z")),
                };
                let turn = Quat::from_axis_angle(axis, number(degrees)?.to_radians())
                    * Quat::from_array(fit.turn);
                fit.turn = turn.normalize().to_array();
            }
            ["move", x, y, z] => {
                let by = Vec3::new(number(x)?, number(y)?, number(z)?);
                fit.offset = (Vec3::from_array(fit.offset) + by).to_array();
            }
            ["scale", factor] => {
                let factor = number(factor)?;
                if !(0.1..=10.0).contains(&factor) {
                    return Err("joint scale: give a factor from 0.1 to 10".into());
                }
                fit.scale = factor;
            }
            ["reset"] => fit = JointFit::new(&joint),
            _ => {
                return Err("joint: give turn, move, scale or reset after the joint's name".into());
            }
        }
        self.joint = Some(joint);
        self.set_fit(fit)?;
        Ok(None)
    }

    /// The space the model from a file is shown in at its own origin, in the
    /// scene's space: the hand that holds it, or where it stands beside the
    /// other model.
    fn part_frame(&self, at: usize) -> Mat4 {
        match (&self.held, self.hung_body(at)) {
            (Some((_, hand)), _) => *hand,
            (None, Some(body)) => {
                Mat4::from_translation(self.shift(body)) * self.headhook_world(body)
            }
            (None, None) => Mat4::from_translation(self.shift(at)),
        }
    }

    /// The gizmo's drag ended: the model's adjustment set to what the drag
    /// left, its origin moved so that the model stays where the drag put it.
    /// The camera stays where it is.
    fn end_drag(&mut self) {
        let (Some(drag), Some(at)) = (self.drag.take(), self.adjustable()) else {
            return;
        };
        let turned = Mat3::from_quat(drag.now.turn) * drag.now.scale;
        let origin = drag.start.origin - turned.inverse() * drag.offset;
        let adjust = Adjust { origin, ..drag.now };
        if let Err(why) = self.set_adjustment(at, adjust, (true, true)) {
            self.message = Some(why);
        }
    }

    /// The model from a file kept as a new model project named `name`,
    /// with its adjustment as it is now. What to say when it is made.
    fn create_project(&mut self, name: &str) -> Result<String, String> {
        let at = (self.adjustable()).ok_or("only a model from a file can be kept as a project")?;
        let part = &mut self.parts[at];
        if let Some(project) = &part.project {
            return Err(format!(
                "The model is kept in model project {} already.",
                project.name
            ));
        }
        let root = model_edit::project::root(|var| std::env::var(var).ok())
            .ok_or("no folder for model projects: set KJK_MODEL_PROJECTS or KJK_HOME")?;
        let mut project = ModelProject::create(
            &root,
            name,
            std::path::Path::new(&part.name),
            &part.texture_files,
        )?;
        project.adjust = part.adjust.to_saved();
        project.hooks = part.saved_hooks();
        project.save()?;
        let folder = project.folder.display().to_string();
        part.project = Some(project);
        self.unsaved = false;
        self.name_for = Some(name.to_string());
        self.project_typed = name.to_string();
        self.load_export();
        Ok(format!("Model project {name} created in {folder}."))
    }

    /// The `open project NAME` command: the model project `name` shown in
    /// the place of every model shown. Refused while the first model's
    /// project has changes not saved.
    fn open_project(&mut self, name: &str) -> Result<(), String> {
        if self.rigging.is_some() {
            return Err(RIGGING_NOW.into());
        }
        if self.has_changes() {
            return Err(
                "Save or undo the changes first: the project has changes not saved.".into(),
            );
        }
        let part = Part::from_project(name)?;
        self.parts = vec![part];
        self.undo.clear();
        self.name_for = None;
        self.load_export();
        self.message = None;
        self.recompose();
        Ok(())
    }

    /// A model project deleted: its folder removed, after the user
    /// confirmed it (`delete_dialog`). Refused for a project shown.
    fn delete_project(&mut self, name: &str, folder: &std::path::Path) -> Result<String, String> {
        let shown = (self.parts.iter()).any(|part| {
            part.project
                .as_ref()
                .is_some_and(|project| project.name == name)
        });
        if shown {
            return Err(format!(
                "{name} is shown. Remove it from the view before deleting it."
            ));
        }
        std::fs::remove_dir_all(folder)
            .map_err(|error| format!("Failed to delete {name}: {error}"))?;
        Ok(format!("Deleted the model project {name}."))
    }

    /// The `save` command: the first model's project written as it is now,
    /// or with `name` other than its own, kept as a new project of that
    /// name (`ModelProject::save_as`), which the viewer then shows. The
    /// project it was copied from stays as it was last saved. For a model
    /// no project keeps, a new project of that name (`create_project`).
    fn save_project(&mut self, name: Option<&str>) -> Result<String, String> {
        let part = self.parts.first().ok_or("no model is shown")?;
        let Some(project) = part.project.clone() else {
            let name = name
                .map(str::to_string)
                .unwrap_or_else(|| self.project_typed.trim().to_string());
            let said = self.create_project(&name)?;
            if self.mesh_edited {
                // Until the edits are written, the project has changes.
                self.unsaved = true;
                let edits = self.write_edits()?;
                self.unsaved = false;
                return Ok(format!("{said} {edits}"));
            }
            return Ok(said);
        };
        let name = name.unwrap_or(&project.name).trim().to_string();
        if name == project.name {
            project.save()?;
            let edits = match self.mesh_edited {
                true => format!(" {}", self.write_edits()?),
                false => String::new(),
            };
            self.unsaved = false;
            return Ok(format!("Saved the model project {name}.{edits}"));
        }
        let root = model_edit::project::root(|var| std::env::var(var).ok())
            .ok_or("no folder for model projects: set KJK_MODEL_PROJECTS or KJK_HOME")?;
        let copied = project.save_as(&root, &name)?;
        let edited = self.mesh_edited;
        let folder = copied.folder.display().to_string();
        self.parts[0].project = Some(copied);
        self.parts[0].name = self.parts[0].project.as_ref().map_or_else(
            || self.parts[0].name.clone(),
            |project| project.source_path().display().to_string(),
        );
        self.name_for = Some(name.clone());
        self.project_typed = name.clone();
        self.load_export();
        let edits = match edited {
            true => format!(" {}", self.write_edits()?),
            false => String::new(),
        };
        self.unsaved = false;
        Ok(format!(
            "Saved as the new model project {name} in {folder}. The project {} stays as it was \
             last saved.{edits}",
            project.name
        ))
    }

    /// The Export section's fields from the project's export settings, and
    /// its mod folder `export` in the project's folder.
    fn load_export(&mut self) {
        let Some(project) = (self.adjustable()).and_then(|at| self.parts[at].project.as_ref())
        else {
            return;
        };
        self.export_typed = project.export.clone();
        self.export_folder = project.folder.join("export").display().to_string();
    }

    /// The project of the model from a file, for the Export section.
    fn project_mut(&mut self) -> Result<&mut ModelProject, String> {
        let at = (self.adjustable()).ok_or("only a model from a file can be exported")?;
        (self.parts[at].project.as_mut())
            .ok_or_else(|| "Create a model project first: an export is made from one.".to_string())
    }

    /// The project saved with the Export section's settings, and a copy of
    /// both for an export.
    fn saved_for_export(&mut self) -> Result<(ModelProject, ExportSettings), String> {
        let settings = self.export_typed.clone();
        let project = self.project_mut()?;
        let changed = project.export != settings;
        project.export = settings.clone();
        if changed {
            self.unsaved = true;
        }
        let project = self.project_mut()?;
        Ok((project.clone(), settings))
    }

    /// The model from a file exported as the Export section's settings say
    /// (`run_export`), on a thread of its own so the window keeps drawing.
    /// The settings are saved in the project first. What the export says
    /// when it is done becomes the panel's message (`export_done`).
    fn export_in_background(&mut self, to: ExportTo) -> Result<(), String> {
        if self.exporting.is_some() {
            return Err("An export is running already.".into());
        }
        let (project, settings) = self.saved_for_export()?;
        self.in_background(move || run_export(&project, &settings, &to))
    }

    /// `job` run on a thread of its own, so the window keeps drawing. What
    /// it says when it is done becomes the panel's message (`export_done`).
    /// One job runs at a time.
    fn in_background(
        &mut self,
        job: impl FnOnce() -> Result<String, String> + Send + 'static,
    ) -> Result<(), String> {
        self.in_background_saying(job, "Exporting…")
    }

    /// `in_background`, the panel saying `running` until the job is done.
    fn in_background_saying(
        &mut self,
        job: impl FnOnce() -> Result<String, String> + Send + 'static,
        running: &str,
    ) -> Result<(), String> {
        if self.exporting.is_some() {
            return Err("An export or a rig is running already.".into());
        }
        let (send, done) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("model export".into())
            .spawn(move || {
                let _ = send.send(job());
            })
            .map_err(|error| format!("Failed to start the export: {error}"))?;
        self.exporting = Some(std::sync::Mutex::new(done));
        self.message = Some(running.to_string());
        Ok(())
    }

    /// The `rig` command: `rig [k1|tsl] BODY [own]` binds the first model, a
    /// model project's, to the skeleton of the KOTOR body `BODY`
    /// (`model_edit::rig`), in the background. The weights are Blender's
    /// automatic weights where Blender is found, else kjk's own, and `own`
    /// asks for kjk's own. The project takes the rigged model as its new
    /// source, and the viewer reads it again when the rig is done.
    fn rig_command(&mut self, words: &[&str]) -> Result<(), String> {
        if let ["neck", rest @ ..] = words {
            let on = match rest {
                ["on"] => true,
                ["off"] => false,
                _ => return Err("rig neck: give on or off, such as rig neck off".into()),
            };
            let project = (self.parts.first_mut())
                .and_then(|part| part.project.as_mut())
                .ok_or("Only a model project's rig fits a neck. Create a project first.")?;
            project.fit_neck = on;
            self.unsaved = true;
            return Ok(());
        }
        if let ["back"] = words {
            let said = self.restore_previous_source()?;
            self.message = Some(said);
            return Ok(());
        }
        if let ["keep", rest @ ..] = words {
            let on = match rest {
                ["on"] => true,
                ["off"] => false,
                _ => return Err("rig keep: give on or off, such as rig keep on".into()),
            };
            let project = (self.parts.first_mut())
                .and_then(|part| part.project.as_mut())
                .ok_or("Only a model project's rig keeps its joints. Create a project first.")?;
            project.keep_joints = on;
            self.unsaved = true;
            return Ok(());
        }
        let (game, rest) = match words {
            [key, rest @ ..]
                if matches!(Game::from_key(key), Some(Game::Kotor1 | Game::Kotor2)) =>
            {
                (Game::from_key(key).unwrap_or(self.rig_game), rest)
            }
            rest => (self.rig_game, rest),
        };
        let usage = "rig: give a KOTOR body, such as rig k1 n_sithsoldier, and for a body with a \
                     separate head, with HEAD and keep or new, such as rig k1 p_carthbb with \
                     p_carthh keep. rig keep on or rig keep off keeps the fitted joints or not.";
        let (body, rest) = rest.split_first().ok_or(usage)?;
        let (head, rest) = match rest {
            ["with", head, rest @ ..] => (Some(*head), rest),
            rest => (None, rest),
        };
        let (new_head, rest) = match rest {
            ["new", rest @ ..] => (true, rest),
            ["keep", rest @ ..] => (false, rest),
            rest => (false, rest),
        };
        let own = match rest {
            [] => false,
            ["own"] => true,
            _ => return Err(usage.into()),
        };
        if self.mesh_edited {
            return Err(
                "Save or undo the mesh edits first. The rig reads the project's saved source."
                    .into(),
            );
        }
        let part = self.parts.first().ok_or("no model is shown")?;
        let project = (part.project.clone())
            .ok_or("Only a model project can be rigged. Create a project first.")?;
        let read = Part::read(game, body, None)?;
        let body_ir = (read.scene.models.first())
            .ok_or(format!("{body}: no model"))?
            .ir
            .clone();
        if !model_edit::export::is_body(&body_ir) {
            return Err(format!("{body} is no body: it has no bones or no skin."));
        }
        let head_ir = match head {
            Some(head) => {
                let read = Part::read(game, head, None)?;
                let ir = (read.scene.models.first())
                    .ok_or(format!("{head}: no model"))?
                    .ir
                    .clone();
                if !model_edit::rig::is_head(&ir) {
                    return Err(format!("{head} is no head model."));
                }
                Some(ir)
            }
            None => None,
        };
        let blender = if own { None } else { self.blender() };
        let folder = project.folder.join("rig");
        self.rig_typed = body.to_string();
        self.rig_game = game;
        self.rig_head_typed = head.unwrap_or("").to_string();
        self.rig_head_new = new_head;
        let name = project.name.clone();
        let projects = model_edit::project::root(|var| std::env::var(var).ok());
        self.in_background_saying(
            move || {
                let weigher = match &blender {
                    Some(blender) => model_edit::rig::Weigher::Blender(blender),
                    None => model_edit::rig::Weigher::Own,
                };
                let work = folder.join("work");
                let (files, head_files, said) = match &head_ir {
                    Some(head_ir) => {
                        let part = match new_head {
                            true => model_edit::rig::HeadPart::New,
                            false => model_edit::rig::HeadPart::Keep,
                        };
                        model_edit::rig::rigged_with_head(
                            &project,
                            (&body_ir, head_ir),
                            (part, &format!("{}-head", project.name)),
                            (weigher, &work),
                        )?
                    }
                    None => {
                        let (files, said) =
                            model_edit::rig::rigged_files(&project, &body_ir, weigher, &work)?;
                        (files, None, said)
                    }
                };
                let mut said = said.text();
                if let Some(head_files) = head_files {
                    let root = projects.ok_or("no folder for model projects")?;
                    let head_name = format!("{}-head", project.name);
                    said.push(' ');
                    said.push_str(&model_edit::rig::take_head(
                        &root,
                        &head_name,
                        &head_files,
                        &folder.join("head-out"),
                    )?);
                }
                let mut project = project;
                // The body is for the game its skeleton came from, so the
                // export compares its clips with that game's supermodel.
                project.game = Some(game.key().to_string());
                let history = model_edit::rig::take(&mut project, &files, &folder.join("out"))?;
                Ok(format!("{said} The old source is kept in {history}."))
            },
            "Rigging…",
        )?;
        let head_project = new_head
            .then(|| format!("{name}-head"))
            .filter(|_| head.is_some());
        self.rigging = Some((name, head_project));
        Ok(())
    }

    /// The folder the FBX section writes the first model into when none is
    /// typed: `fbx/` in a model project's folder, and for a game's model
    /// `model-fbx/<model>/` in kjk's own folder.
    fn fbx_folder(&self) -> Result<std::path::PathBuf, String> {
        let part = self.parts.first().ok_or("no model is shown")?;
        if let Some(project) = &part.project {
            return Ok(project.folder.join("fbx"));
        }
        let kjk = store::kjk_folder(|var| std::env::var(var).ok())
            .ok_or("kjk's folder is not known (set KJK_HOME)")?;
        Ok(kjk.join("model-fbx").join(part.short()))
    }

    /// The first model written as FBX into `folder` (or `fbx_folder`), with
    /// its textures as PNG files beside it, on a thread of its own
    /// (`model_edit::fbx`). A game's model of KOTOR 1 or KOTOR 2 is written
    /// with its node tree. A model from a file is written from its model
    /// project, as the viewer shows it.
    fn export_fbx(&mut self, folder: Option<String>) -> Result<(), String> {
        let (folder, files, _) = self.fbx_job(folder)?;
        self.in_background(move || {
            let files = files()?;
            let written = model_edit::export::write(&folder, &files)?;
            let main = files.first().map_or("", |(name, _)| name.as_str());
            Ok(format!(
                "Wrote {main} and {} more files into {}.",
                written.len().saturating_sub(1),
                folder.display()
            ))
        })
    }

    /// What an FBX export of the first model writes: the folder (`folder`,
    /// or `fbx_folder`), the job that makes the files, and the FBX file's
    /// path.
    fn fbx_job(
        &self,
        folder: Option<String>,
    ) -> Result<(std::path::PathBuf, Box<FilesJob>, std::path::PathBuf), String> {
        let folder = match folder.filter(|folder| !folder.trim().is_empty()) {
            Some(folder) => std::path::PathBuf::from(folder),
            None => self.fbx_folder()?,
        };
        let part = self.parts.first().ok_or("no model is shown")?;
        let file = match (&part.project, part.scene.models.first()) {
            (Some(project), _) => model_edit::fbx::project_file(&project.name),
            (None, Some(placed)) => model_edit::fbx::model_file(&placed.ir.name),
            (None, None) => return Err("the model has nothing to write".into()),
        };
        let files: Box<FilesJob> = match (&part.from, &part.project) {
            (From::File { .. }, Some(project)) => {
                let project = project.clone();
                Box::new(move || model_edit::fbx::project_files(&project))
            }
            (From::File { .. }, None) => {
                return Err("Create a model project first: an FBX export is made from one.".into());
            }
            (From::Game(Game::JediAcademy), _) => {
                let model = (part.scene.models.first())
                    .ok_or("the model has nothing to write")?
                    .ir
                    .clone();
                let textures = part.scene.textures.clone();
                Box::new(move || model_edit::fbx::ja_files(&model, &textures))
            }
            (From::Game(game), _) => {
                let game = game.key();
                let model = (part.scene.models.first())
                    .ok_or("the model has nothing to write")?
                    .ir
                    .clone();
                let textures = part.scene.textures.clone();
                // A body's clips, its own and its supermodels', as
                // animations, when asked for.
                let clips = match self.fbx_clips && model_edit::export::is_body(&model) {
                    true => self.first_clips().to_vec(),
                    false => Vec::new(),
                };
                Box::new(move || {
                    let takes = model_edit::fbx::takes_of(&model, &clips);
                    model_edit::fbx::game_files_with_takes(&model, &textures, (&takes, game))
                })
            }
        };
        let path = folder.join(file);
        Ok((folder, files, path))
    }

    /// Blender's program: the one typed in the FBX section, else
    /// `model_edit::blender::find`'s.
    fn blender(&self) -> Option<std::path::PathBuf> {
        let typed = self.blender_typed.trim();
        if typed.is_empty() {
            model_edit::blender::find()
        } else {
            Some(std::path::PathBuf::from(typed))
        }
    }

    /// The first model written as FBX, as `export_fbx` writes it, then
    /// Blender started with that file imported into an empty scene. The
    /// viewer then watches the file for Blender's saves over it
    /// (`watch_blender`).
    fn open_in_blender(&mut self, folder: Option<String>) -> Result<(), String> {
        let blender = self.blender().ok_or(
            "Blender was not found. Type the path of its program in the Export tab, or send \
             `blender path PATH`.",
        )?;
        let (folder, files, path) = self.fbx_job(folder)?;
        let script = model_edit::blender::import_script(&path)?;
        let started = vec![
            blender.display().to_string(),
            "--python-expr".to_string(),
            script.clone(),
        ];
        self.blender_started = started;
        let of = (self.parts.first()).map_or_else(String::new, Part::identity);
        self.watch = Some(Watch {
            file: path.clone(),
            of,
            seen: None,
            before: None,
            changed: false,
            checked: 0.0,
        });
        self.in_background(move || {
            let files = files()?;
            model_edit::export::write(&folder, &files)?;
            std::process::Command::new(&blender)
                .arg("--python-expr")
                .arg(&script)
                .spawn()
                .map_err(|error| format!("Failed to start {}: {error}", blender.display()))?;
            Ok(format!(
                "Opened {} in Blender. Export it from Blender over the same file, with Custom \
                 Properties ticked, and the viewer offers to import the changes.",
                path.display()
            ))
        })
    }

    /// Blender's save of the watched file taken in. A model project takes
    /// the file as its new source (`ModelProject::take_new_source`): the old
    /// source is kept in `source/history/`, the adjustment starts again
    /// from none, and the hooks are the ones the file marks. A file without
    /// marked hooks keeps the project's hooks where they were. A game's
    /// model is replaced in the viewer by the file, to be kept as a new
    /// project. What to say when it is done.
    /// `rig back`: the project's source before its last change (a rig,
    /// Blender's file, or saved mesh edits) made its source again, with the
    /// settings it had then (`ModelProject::restore_previous_source`), and
    /// the model shown again from it. Refused while the project has changes
    /// not saved, or while a rig runs. What to say.
    fn restore_previous_source(&mut self) -> Result<String, String> {
        if self.rigging.is_some() {
            return Err(RIGGING_NOW.into());
        }
        if self.has_changes() {
            return Err(
                "Save or undo the changes first: the project has changes not saved.".into(),
            );
        }
        let part = self.parts.first().ok_or("no model is shown")?;
        let mut project =
            (part.project.clone()).ok_or("Only a model project has earlier sources.")?;
        let said = project.restore_previous_source()?;
        let mut part = Part::from_project(&project.name)?;
        part.hung_on = self.parts[0].hung_on;
        self.parts[0] = part;
        self.undo.clear();
        self.selection.clear();
        self.load_export();
        self.recompose_in_place();
        Ok(said)
    }

    fn import_blender(&mut self) -> Result<String, String> {
        if self.mesh_edited {
            return Err(
                "Save or undo the mesh edits first. Blender's file takes the place of the model."
                    .into(),
            );
        }
        let watch = self
            .watch
            .as_mut()
            .ok_or("No file is being watched for Blender's saves.")?;
        let of = watch.of.clone();
        let part = self.parts.first().ok_or("no model is shown")?;
        if part.identity() != of {
            return Err(format!(
                "Blender's file was opened from {of}, which is not the active model now. Make \
                 {of} the active model in the Outliner first."
            ));
        }
        let watch = self
            .watch
            .as_mut()
            .ok_or("No file is being watched for Blender's saves.")?;
        watch.changed = false;
        let file = watch.file.clone();
        let imported = model_edit::import(&file)?;
        let part = self.parts.first().ok_or("no model is shown")?;
        let Some(project) = part.project.clone() else {
            self.parts[0] = Part::import(&file.display().to_string())?;
            if let Some(watch) = &mut self.watch {
                watch.of = self.parts[0].identity();
            }
            self.recompose();
            return Ok(format!(
                "Opened Blender's {}. Create a model project to keep it.",
                file.display()
            ));
        };
        let before = (part.facts.size(), part.facts.triangles);
        let (hooks, kept_hooks) = if imported.hooks.is_empty() {
            let moved = (project.hooks.iter())
                .map(|(name, point)| (name.clone(), project.adjust.apply(*point)))
                .collect();
            (moved, !project.hooks.is_empty())
        } else {
            (imported.hooks.clone(), false)
        };
        let mut project = project;
        let history = project.take_new_source(&file, &imported.texture_files, hooks)?;
        self.parts[0] = Part::from_project(&project.name)?;
        self.undo.clear();
        self.selection.clear();
        // Taking Blender's file wrote the project.
        self.unsaved = false;
        self.recompose_in_place();
        let after = (self.parts[0].facts.size(), self.parts[0].facts.triangles);
        let size = |size: Vec3| format!("{:.3} × {:.3} × {:.3} m", size.x, size.y, size.z);
        let mut said = format!(
            "Took Blender's file as the project's source. Size {} before, {} now. Triangles {} \
             before, {} now. The old source is in {history}.",
            size(before.0),
            size(after.0),
            before.1,
            after.1
        );
        if kept_hooks {
            said.push_str(
                " The file marks no hooks (Custom Properties was not ticked in Blender's \
                 export?), so the hooks stay where they were.",
            );
        }
        Ok(said)
    }

    /// The first model, a model project's, taken through Blender with no
    /// window and compared with itself (`model_edit::blender`): written as
    /// FBX, imported by Blender, exported by Blender with custom properties
    /// ticked, then read back. Runs in the background. The files go into a
    /// folder of their own in the system's temporary folder, and are removed
    /// afterwards. What it found becomes the panel's message.
    fn round_trip_check(&mut self) -> Result<(), String> {
        let blender = self.blender().ok_or("Blender was not found.")?;
        let project = (self.parts.first())
            .and_then(|part| part.project.clone())
            .ok_or("Only a model project's model can be checked.")?;
        self.in_background(move || {
            let folder = std::env::temp_dir().join(format!(
                "kjk-blender-check-{}-{}",
                std::process::id(),
                project.name
            ));
            let checked = (|| {
                let files = model_edit::fbx::project_files(&project)?;
                model_edit::export::write(&folder, &files)?;
                let out = folder.join(model_edit::fbx::project_file(&project.name));
                let back = folder.join("back").join("back.fbx");
                std::fs::create_dir_all(folder.join("back"))
                    .map_err(|error| format!("{}: {error}", folder.display()))?;
                model_edit::blender::through_blender(&blender, &out, &back)?;
                let comparison = model_edit::blender::compare(
                    &model_edit::import(&out)?,
                    &model_edit::import(&back)?,
                );
                Ok(comparison.said())
            })();
            let _ = std::fs::remove_dir_all(&folder);
            checked
        })
    }

    /// The `blender` command: `blender open [FOLDER]` (`open_in_blender`),
    /// `blender import` (`import_blender`), `blender ignore` (Blender's save
    /// left as it is), `blender check` (`round_trip_check`), and `blender
    /// path PATH` (Blender's program, kept for the next time).
    fn blender_command(&mut self, words: &[&str]) -> Result<Option<String>, String> {
        match words {
            ["open", rest @ ..] => {
                let folder = (!rest.is_empty()).then(|| rest.join(" "));
                self.open_in_blender(folder)
                    .map(|()| Some("Opening in Blender.".to_string()))
            }
            ["import"] => {
                let said = self.import_blender()?;
                self.message = Some(said.clone());
                Ok(Some(said))
            }
            ["check"] => {
                self.round_trip_check()?;
                Ok(Some(
                    "Checking the trip through Blender in the background.".to_string(),
                ))
            }
            ["ignore"] => {
                if let Some(watch) = &mut self.watch {
                    watch.changed = false;
                }
                Ok(None)
            }
            ["path", rest @ ..] if !rest.is_empty() => {
                let path = rest.join(" ");
                if !std::path::Path::new(&path).is_file() {
                    return Err(format!("{path}: no such program"));
                }
                self.blender_typed = path.clone();
                if let Some(kjk) = store::kjk_folder(|var| std::env::var(var).ok()) {
                    std::fs::create_dir_all(&kjk)
                        .and_then(|()| {
                            std::fs::write(kjk.join(model_edit::blender::PATH_FILE), &path)
                        })
                        .map_err(|error| format!("Failed to keep Blender's path: {error}"))?;
                }
                Ok(None)
            }
            _ => Err("blender: give open, import, ignore, check or path PATH".into()),
        }
    }

    /// The model names of the games that are variants of the Export
    /// section's model: the same name with other digits at its end, such as
    /// `w_blstrrfl_002` to `w_blstrrfl_006` for `w_blstrrfl_001`. Both
    /// KOTOR games' models count, as the Models tab lists them.
    fn variants(&self) -> Result<Vec<String>, String> {
        let model = self.export_typed.model.to_ascii_lowercase();
        let stem = model.trim_end_matches(|c: char| c.is_ascii_digit());
        if stem.len() == model.len() || stem.is_empty() {
            return Err(format!(
                "{model} does not end in digits, so it has no numbered variants"
            ));
        }
        let mut found: Vec<String> = (self.catalog.models.iter())
            .filter(|(game, _)| *game != Game::JediAcademy)
            .flat_map(|(_, models)| models)
            .map(|listed| listed.name.to_ascii_lowercase())
            .filter(|name| {
                name.strip_prefix(stem).is_some_and(|rest| {
                    !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit())
                }) && *name != model
            })
            .collect();
        found.sort();
        found.dedup();
        if found.is_empty() && self.catalog.read.is_some() {
            return Err("The games' models are still being read. Try again in a moment.".into());
        }
        Ok(found)
    }

    /// The Export section's commands: `export name MODEL TEXTURE`, `export
    /// size full|PIXELS`, `export shine on|off`, `export mod [FOLDER]` and
    /// `export level PROJECT`. `None` when the words are none of these.
    fn export_command(&mut self, words: &[&str]) -> Option<Result<Option<String>, String>> {
        let done = match words {
            ["export", "fbx", "clips", on @ ("on" | "off")] => {
                self.fbx_clips = *on == "on";
                Ok(None)
            }
            ["export", "fbx", rest @ ..] => {
                let folder = (!rest.is_empty()).then(|| rest.join(" "));
                self.export_fbx(folder)
                    .map(|()| Some("Writing FBX in the background.".to_string()))
            }
            ["export", "name", model, texture] => {
                self.export_typed.model = model.to_string();
                self.export_typed.texture = texture.to_string();
                Ok(None)
            }
            ["export", "size", "full"] => {
                self.export_typed.size = None;
                Ok(None)
            }
            ["export", "size", pixels] => match pixels.parse::<u32>() {
                Ok(pixels) if pixels > 0 => {
                    self.export_typed.size = Some(pixels);
                    Ok(None)
                }
                _ => Err(format!("{pixels} is not a size in pixels")),
            },
            ["export", "shine", on @ ("on" | "off")] => {
                self.export_typed.shine = *on == "on";
                Ok(None)
            }
            ["export", "suggest", field] => {
                self.export_suggest = Some(match *field {
                    "model" => ExportField::Model,
                    "texture" => ExportField::Texture,
                    "supermodel" => ExportField::Supermodel,
                    "also" => ExportField::Also,
                    other => {
                        return Some(Err(format!(
                            "export suggest: {other} is not model, texture, supermodel or also"
                        )));
                    }
                });
                Ok(None)
            }
            ["export", "supermodel", "source"] => {
                self.export_typed.supermodel.clear();
                Ok(None)
            }
            ["export", "supermodel", name] => {
                if name.len() >= 32 || !name.is_ascii() {
                    Err(format!("{name} does not fit a supermodel's name"))
                } else {
                    self.export_typed.supermodel = name.to_ascii_lowercase();
                    Ok(None)
                }
            }
            ["export", "also", "none"] => {
                self.export_typed.also.clear();
                self.also_typed.clear();
                Ok(None)
            }
            ["export", "also", "variants"] => self.variants().map(|found| {
                let said = match found.len() {
                    0 => "The games have no variants of this model.".to_string(),
                    count => format!("Also exported as {count} variants: {}.", found.join(", ")),
                };
                self.also_typed = found.join(" ");
                self.export_typed.also = found;
                Some(said)
            }),
            ["export", "also", names @ ..] => {
                let names: Vec<String> = names.iter().map(|name| name.to_string()).collect();
                match names.iter().find_map(|name| {
                    model_edit::export::resref_problem(name)
                        .map(|problem| format!("Invalid model name {name:?}: {problem}."))
                }) {
                    Some(problem) => Err(problem),
                    None => {
                        self.also_typed = names.join(" ");
                        self.export_typed.also = names;
                        Ok(None)
                    }
                }
            }
            ["export", "mod", rest @ ..] => {
                let folder = match rest {
                    [] => self.export_folder.clone(),
                    _ => rest.join(" "),
                };
                self.export_in_background(ExportTo::Mod(folder))
                    .map(|()| Some("Exporting in the background.".to_string()))
            }
            ["export", "level", name] => self
                .export_in_background(ExportTo::Level(name.to_string()))
                .map(|()| Some("Exporting in the background.".to_string())),
            _ => return None,
        };
        Some(done)
    }

    /// The adjustment command of `words`: `scale FACTOR`, `scale length
    /// METERS` (the longest side), `scale match` (the longest side as long
    /// as the other model's), `turn x|y|z DEGREES`, `origin center`,
    /// `origin bottom`, `origin X Y Z` (the point now shown there) and
    /// `reset`. `None` when the words are none of these.
    fn adjust_command(&mut self, words: &[&str]) -> Option<Result<(), String>> {
        let number = |word: &str| {
            (word.parse::<f32>().ok())
                .filter(|value| value.is_finite())
                .ok_or(format!("{word} is not a number"))
        };
        let scale = |scale: f32| {
            if scale > 0.0 && scale <= MOST_SCALE {
                Ok(scale)
            } else {
                Err(format!("a scale is more than 0 and at most {MOST_SCALE}"))
            }
        };
        let done = match words {
            ["scale", "match"] => self.adjust(|part, other| {
                let other = other.ok_or("no other model is shown to match")?;
                let wanted = other.facts.size().max_element();
                let longest = part.facts.size().max_element();
                Ok(Adjust {
                    scale: scale(part.adjust.scale * wanted / longest.max(f32::EPSILON))?,
                    ..part.adjust
                })
            }),
            ["scale", "length", meters] => number(meters).and_then(|wanted| {
                self.adjust(|part, _| {
                    let longest = part.facts.size().max_element();
                    Ok(Adjust {
                        scale: scale(part.adjust.scale * wanted / longest.max(f32::EPSILON))?,
                        ..part.adjust
                    })
                })
            }),
            ["scale", factor] => number(factor).and_then(scale).and_then(|factor| {
                self.adjust(|part, _| {
                    Ok(Adjust {
                        scale: factor,
                        ..part.adjust
                    })
                })
            }),
            ["turn", axis, degrees] => {
                let axis = match axis.to_ascii_lowercase().as_str() {
                    "x" => Ok(Vec3::X),
                    "y" => Ok(Vec3::Y),
                    "z" => Ok(Vec3::Z),
                    _ => Err(format!("{axis} is not x, y or z")),
                };
                axis.and_then(|axis| Ok((axis, number(degrees)?)))
                    .and_then(|(axis, degrees)| {
                        self.adjust(|part, _| {
                            let turn = Quat::from_axis_angle(axis, degrees.to_radians());
                            Ok(Adjust {
                                turn: (turn * part.adjust.turn).normalize(),
                                ..part.adjust
                            })
                        })
                    })
            }
            ["origin", "center"] => self.adjust(|part, _| {
                let middle = (part.facts.min + part.facts.max) / 2.0;
                Ok(part.adjust.with_origin_at(middle))
            }),
            ["origin", "bottom"] => self.adjust(|part, _| {
                let middle = (part.facts.min + part.facts.max) / 2.0;
                let bottom = Vec3::new(middle.x, middle.y, part.facts.min.z);
                Ok(part.adjust.with_origin_at(bottom))
            }),
            ["origin", "move", axis, meters] => (|| Ok(axis_of(axis)? * number(meters)?))()
                .and_then(|step: Vec3| self.adjust(|part, _| Ok(part.adjust.with_origin_at(step)))),
            ["origin", x, y, z] => (|| Ok(Vec3::new(number(x)?, number(y)?, number(z)?)))()
                .and_then(|point: Vec3| {
                    self.adjust(|part, _| Ok(part.adjust.with_origin_at(point)))
                }),
            ["reset"] => self.adjust(|_, _| Ok(Adjust::default())),
            ["undo"] => self.undo(),
            ["gizmo", "snap", on] => match *on {
                "on" => {
                    self.snapping = true;
                    Ok(())
                }
                "off" => {
                    self.snapping = false;
                    Ok(())
                }
                other => Err(format!("gizmo snap {other}: give on or off")),
            },
            ["gizmo", tool] => {
                let tool = match *tool {
                    "off" => None,
                    "move" => Some(GizmoTool::Move),
                    "rotate" => Some(GizmoTool::Rotate),
                    "scale" => Some(GizmoTool::Scale),
                    other => {
                        return Some(Err(format!(
                            "gizmo {other}: give off, move, rotate or scale"
                        )));
                    }
                };
                self.gizmo_tool = tool;
                self.drag = None;
                Ok(())
            }
            ["hook", name, "muzzle"] => self.set_hook(name, None),
            ["hook", name, x, y, z] => (|| Ok(Vec3::new(number(x)?, number(y)?, number(z)?)))()
                .and_then(|point: Vec3| self.set_hook(name, Some(point))),
            ["unhook", name] => self.remove_hook(name),
            ["export", ..] => {
                return self.export_command(words).map(|done| {
                    done.map(|said| {
                        self.message = said;
                    })
                });
            }
            ["project", "create", name] => self.create_project(name).map(|done| {
                self.message = Some(done);
            }),
            _ => return None,
        };
        Some(done)
    }

    /// The model from a file given the hook `name` at `shown`, a point as
    /// the model is shown, or at its muzzle (`Part::muzzle`) when `None`. A
    /// hook of that name is moved. The hooks are saved in the project.
    fn set_hook(&mut self, name: &str, shown: Option<Vec3>) -> Result<(), String> {
        if let Some(problem) = model_edit::project::hook_problem(name) {
            return Err(format!("Invalid hook name {name:?}: {problem}."));
        }
        let at =
            (self.adjustable()).ok_or("only a model from a file has hooks, and none is shown")?;
        let part = &mut self.parts[at];
        let shown = match shown {
            Some(point) => point,
            None => part
                .muzzle()
                .ok_or("the model has no vertices to find a muzzle by")?,
        };
        let point = part.adjust.matrix().inverse().transform_point3(shown);
        match part.hooks.iter_mut().find(|(hook, _)| hook == name) {
            Some((_, kept)) => *kept = point,
            None => part.hooks.push((name.to_string(), point)),
        }
        self.hooks_changed(at)
    }

    fn remove_hook(&mut self, name: &str) -> Result<(), String> {
        let at =
            (self.adjustable()).ok_or("only a model from a file has hooks, and none is shown")?;
        let part = &mut self.parts[at];
        let before = part.hooks.len();
        part.hooks.retain(|(hook, _)| hook != name);
        if part.hooks.len() == before {
            return Err(format!("The model has no hook named {name}."));
        }
        self.hooks_changed(at)
    }

    /// After a change of the hooks of the part at `at`: its markers drawn
    /// again, and the hooks saved in its project.
    fn hooks_changed(&mut self, at: usize) -> Result<(), String> {
        self.markers_stale = true;
        let part = &mut self.parts[at];
        let hooks = part.saved_hooks();
        if let Some(project) = &mut part.project {
            project.hooks = hooks;
            self.unsaved = true;
        }
        Ok(())
    }

    /// Each hook of the model from a file: its name and where it is shown,
    /// in the game's space of the whole scene.
    fn shown_hooks(&self) -> Vec<(String, Vec3)> {
        let Some(at) = self.adjustable() else {
            return Vec::new();
        };
        let part = &self.parts[at];
        if !self.posed.is_empty() || self.clip.is_some() {
            // The hooks stand where the body has them at rest.
            return Vec::new();
        }
        if let Some((_, hand)) = &self.held {
            // The model in the character's hand: only the first is shown.
            if at != 0 {
                return Vec::new();
            }
            return (part.hooks.iter())
                .map(|(name, point)| (name.clone(), hand.transform_point3(part.shown_hook(*point))))
                .collect();
        }
        let shift = self.shift(at);
        (part.hooks.iter())
            .map(|(name, point)| (name.clone(), part.shown_hook(*point) + shift))
            .collect()
    }

    /// The character that holds models, read the first time.
    fn holder(&mut self) -> Result<&Holder, String> {
        if self.holder.is_none() {
            let discovery = kjk_game::discover();
            self.holder = Some(Holder::load(&discovery, held_pose::BODY)?);
        }
        self.holder
            .as_ref()
            .ok_or_else(|| "no character".to_string())
    }

    /// The character posed again for `hold` with the first model as it is
    /// shown now, or no pose while no character holds it.
    fn pose_held(&mut self) -> Result<(), String> {
        self.held = None;
        self.posed.clear();
        self.motion_frames.clear();
        let Some(hold) = self.hold else {
            return Ok(());
        };
        if self.first_is_body() {
            return self.pose_bodies(hold);
        }
        let placed = (self.parts.first())
            .and_then(|part| part.scene.models.first())
            .ok_or("no model is shown")?
            .clone();
        let place = placed.attach.as_ref().map_or(Mat4::IDENTITY, to_mat4);
        let holder = self.holder()?;
        let locals = holder.posed((&placed.ir, place), hold)?;
        let hand = node_place(&holder.scene.models[0].ir, &locals, holder.hand);
        self.held = Some((locals, hand));
        Ok(())
    }

    /// Whether the first model shown is a body the viewer poses itself
    /// (`is_posable`), in the place of the character that holds a model.
    fn first_is_body(&self) -> bool {
        let posable = |at: usize| {
            (self.parts.get(at))
                .and_then(|part| part.scene.models.first())
                .is_some_and(|placed| is_posable(&placed.ir))
        };
        posable(0) || self.hung_body(0).is_some_and(posable)
    }

    /// K1's gun for `grip`, read the first time.
    fn gun(&mut self, grip: Grip) -> Result<&Part, String> {
        let name = gun_name(grip);
        if !self.guns.contains_key(name) {
            let part = Part::read(Game::Kotor1, name, None)?;
            self.guns.insert(name, part);
        }
        self.guns
            .get(name)
            .ok_or_else(|| format!("{name}: not read"))
    }

    /// Each body shown posed as `grip` and `stance` say, holding K1's gun
    /// for `grip` in its right hand. The game's own code poses it, as it
    /// poses the character that holds a model (`Holder::with_body`). A
    /// model that is no body is shown as it is.
    fn pose_bodies(&mut self, (grip, stance): (Grip, Stance)) -> Result<(), String> {
        let gun = (self.gun(grip)?.scene.models.first())
            .ok_or("the gun has no model")?
            .ir
            .clone();
        let mut discovery = None;
        let mut posed = Vec::new();
        let mut motion = Vec::new();
        for at in 0..self.parts.len() {
            let part = &self.parts[at];
            let Some(body) = (part.scene.models.first())
                .filter(|placed| is_posable(&placed.ir))
                .map(|placed| placed.ir.clone())
            else {
                posed.push(None);
                motion.push(None);
                continue;
            };
            let game = match part.from {
                From::Game(game @ (Game::Kotor1 | Game::Kotor2)) => game,
                _ => Game::Kotor1,
            };
            let key = body_key(part);
            if !self.posers.contains_key(&key) {
                let discovery = discovery.get_or_insert_with(kjk_game::discover);
                let poser = self.holder()?.with_body(discovery, game, &body)?;
                self.posers.insert(key.clone(), poser);
            }
            let poser = self.posers.get(&key).ok_or("no poser")?;
            let frames = poser.motion((&gun, Mat4::IDENTITY), (grip, stance))?;
            posed.push(frames.first().cloned());
            motion.push(Some(frames));
        }
        self.posed = posed;
        self.motion_frames = motion;
        Ok(())
    }

    /// Each body shown has its clips read, the first time it is shown
    /// (`kjk_game::viewer::chain_clips`): its own and its supermodels'. A
    /// body from a file reads its supermodels from the Rig section's game.
    fn read_clips(&mut self) -> Result<(), String> {
        let mut discovery = None;
        for at in 0..self.parts.len() {
            let part = &self.parts[at];
            let key = body_key(part);
            let Some(placed) = (part.scene.models.first())
                .filter(|placed| model_edit::export::is_body(&placed.ir))
            else {
                continue;
            };
            if self.clips.contains_key(&key) {
                continue;
            }
            let game = match part.from {
                From::Game(game @ (Game::Kotor1 | Game::Kotor2)) => game,
                _ => self.rig_game,
            };
            let discovery = discovery.get_or_insert_with(kjk_game::discover);
            let resolver = kjk_game::viewer::resolver(discovery, game, None)?;
            let clips = kjk_game::viewer::chain_clips(&resolver, &placed.ir)?;
            self.clips.insert(key, clips);
        }
        Ok(())
    }

    /// The clip the body at `at` plays: the chosen clip, if its chain has
    /// one of that name. None while a body is posed.
    fn clip_of(&self, at: usize) -> Option<std::sync::Arc<asset_odyssey::anim::AnimationIr>> {
        let name = self.clip.as_ref()?;
        if self.hold.is_some() {
            return None;
        }
        let part = self.parts.get(at)?;
        (self.clips.get(&body_key(part))?.iter())
            .find(|clip| clip.name.eq_ignore_ascii_case(name))
            .cloned()
    }

    /// The first body's clips, or none.
    fn first_clips(&self) -> &[std::sync::Arc<asset_odyssey::anim::AnimationIr>] {
        (self.parts.first())
            .and_then(|part| self.clips.get(&body_key(part)))
            .map_or(&[], Vec::as_slice)
    }

    /// The chosen clip's length (seconds), from the first body that has it.
    fn clip_length(&self) -> Option<f32> {
        (0..self.parts.len())
            .find_map(|at| self.clip_of(at))
            .map(|clip| clip.length)
    }

    /// The `clip` command: `clip NAME` plays the KOTOR clip of that name on
    /// each body shown that has it, in a loop, and lets go of a pose.
    /// `clip off` stops, `clip pause` and `clip play` stop and start the
    /// clip where it is, and `clip at SECONDS` stands it at that time.
    fn clip_command(&mut self, words: &[&str]) -> Result<(), String> {
        if self.editing && !matches!(words, ["off"] | ["pause"]) {
            return Err(EDITING_AT_REST.into());
        }
        match words {
            ["off"] => {
                if self.clip.take().is_some() {
                    self.recompose_in_place();
                }
            }
            ["play"] => {
                self.motion_length().ok_or("No clip or motion is shown.")?;
                self.clip_playing = true;
            }
            ["pause"] => self.clip_playing = false,
            ["next"] => {
                let length = self.motion_length().ok_or("No clip or motion is shown.")?;
                let step = match self.clip {
                    Some(_) => CLIP_FRAME_S,
                    None => kjk_game::held_pose::FRAME_MS as f32 / 1000.0,
                };
                // To the start of the next frame, from wherever it stands.
                let next = ((self.clip_time / step + 1e-3).floor() + 1.0) * step;
                self.clip_time = if next >= length - 1e-4 { 0.0 } else { next };
                self.clip_playing = false;
            }
            ["at", seconds] => {
                let seconds = (seconds.parse::<f32>().ok())
                    .filter(|value| value.is_finite() && *value >= 0.0)
                    .ok_or(format!("{seconds} is not a time"))?;
                let length = self.motion_length().ok_or("No clip or motion is shown.")?;
                self.clip_time = seconds.min(length);
                self.clip_playing = false;
            }
            [name] => {
                let found = (self.first_clips().iter())
                    .chain(self.clips.values().flatten())
                    .find(|clip| clip.name.eq_ignore_ascii_case(name))
                    .map(|clip| clip.name.clone())
                    .ok_or(format!("No body shown has a clip named {name}."))?;
                self.clip = Some(found);
                self.clip_time = 0.0;
                self.clip_playing = true;
                if self.hold.take().is_some() {
                    self.recompose();
                } else {
                    self.recompose_in_place();
                }
            }
            _ => {
                return Err(
                    "clip: give a clip's name, off, play, pause, next or at SECONDS".into(),
                );
            }
        }
        Ok(())
    }

    /// The first model's model, while it is one from a file that can be
    /// edited: shown at rest (no pose, no clip, not in a hand).
    fn editable_model(&self) -> Option<&asset_odyssey::model::ModelIr> {
        let part = self.parts.first()?;
        let rest = self.hold.is_none() && self.clip.is_none() && self.held.is_none();
        (rest && matches!(part.from, From::File { .. }))
            .then(|| part.scene.models.first().map(|placed| &placed.ir))
            .flatten()
    }

    /// Where each mesh of the first model is in the scene: the part's
    /// frame, its placement (its adjustment), and the mesh's node.
    fn mesh_places(&self) -> Vec<Mat4> {
        let Some(part) = self.parts.first() else {
            return Vec::new();
        };
        let Some(placed) = part.scene.models.first() else {
            return Vec::new();
        };
        let place = self.part_frame(0) * kjk_game::scene::placement(placed);
        (placed.ir.meshes.iter())
            .map(|mesh| {
                let node = placed
                    .ir
                    .nodes
                    .get(mesh.node)
                    .map_or(Mat4::IDENTITY, |node| to_mat4(&node.world));
                place * node
            })
            .collect()
    }

    /// The first model's vertices in the scene, mesh by mesh.
    fn scene_vertices(&self) -> Vec<Vec<Vec3>> {
        let Some(model) = self.editable_model() else {
            return Vec::new();
        };
        let places = self.mesh_places();
        (model.meshes.iter().zip(&places))
            .map(|(mesh, place)| {
                (mesh.positions.iter())
                    .map(|point| place.transform_point3(Vec3::from_array(*point)))
                    .collect()
            })
            .collect()
    }

    /// A copy of the first model's meshes, for `undo`.
    fn copy_meshes(&self) -> Vec<MeshCopy> {
        (self.parts.first())
            .and_then(|part| part.scene.models.first())
            .map_or_else(Vec::new, |placed| {
                (placed.ir.meshes.iter())
                    .map(|mesh| {
                        (
                            mesh.positions.clone(),
                            mesh.normals.clone(),
                            mesh.indices.clone(),
                        )
                    })
                    .collect()
            })
    }

    /// Whether the first model has changes not saved: to its project, or
    /// to its mesh (`mesh_edited`), which a failed save may leave behind.
    fn has_changes(&self) -> bool {
        self.unsaved || self.mesh_edited
    }

    /// The first model's meshes set back to `was`.
    fn restore_meshes(&mut self, was: Vec<MeshCopy>) {
        if let Some(placed) = self
            .parts
            .first_mut()
            .and_then(|part| part.scene.models.first_mut())
        {
            for (mesh, (positions, normals, indices)) in placed.ir.meshes.iter_mut().zip(was) {
                mesh.positions = positions;
                mesh.normals = normals;
                mesh.indices = indices;
            }
        }
        self.selection.retain(|&(mesh, vertex)| {
            (self.parts.first())
                .and_then(|part| part.scene.models.first())
                .and_then(|placed| placed.ir.meshes.get(mesh))
                .is_some_and(|found| (vertex as usize) < found.positions.len())
        });
        self.mesh_edited = true;
        self.unsaved = true;
        self.recompose_in_place();
    }

    /// The middle of the selection in the scene.
    fn selection_middle(&self) -> Option<Vec3> {
        let points = self.scene_vertices();
        let mut sum = Vec3::ZERO;
        let mut count = 0.0;
        for &(mesh, vertex) in &self.selection {
            if let Some(point) = points.get(mesh).and_then(|mesh| mesh.get(vertex as usize)) {
                sum += *point;
                count += 1.0;
            }
        }
        (count > 0.0).then(|| sum / count)
    }

    /// The selection grown by one step: every vertex that shares a
    /// triangle's edge with a selected vertex, and every vertex at the same
    /// place as one of those (across a seam in the texture). Each call grows
    /// it one step more.
    fn select_linked(&mut self) {
        let Some(model) = self.editable_model() else {
            return;
        };
        let mut grown = self.selection.clone();
        for (at, mesh) in model.meshes.iter().enumerate() {
            let count = mesh.positions.len();
            // Vertices at one place, as one.
            let mut first: std::collections::HashMap<[u32; 3], u32> =
                std::collections::HashMap::new();
            let mut one_of = Vec::with_capacity(count);
            for (vertex, point) in mesh.positions.iter().enumerate() {
                one_of.push(
                    *first
                        .entry(point.map(f32::to_bits))
                        .or_insert(vertex as u32),
                );
            }
            let mut neighbours: Vec<Vec<u32>> = vec![Vec::new(); count];
            for corners in mesh.indices.as_chunks::<3>().0 {
                let [a, b, c] =
                    corners.map(|corner| one_of.get(corner as usize).copied().unwrap_or(corner));
                for (from, to) in [(a, b), (b, c), (c, a)] {
                    if (from as usize) < count && (to as usize) < count {
                        neighbours[from as usize].push(to);
                        neighbours[to as usize].push(from);
                    }
                }
            }
            let mut seen = vec![false; count];
            let chosen: Vec<u32> = (self.selection.iter())
                .filter(|(mesh, _)| *mesh == at)
                .filter_map(|&(_, vertex)| one_of.get(vertex as usize).copied())
                .collect();
            for vertex in chosen {
                seen[vertex as usize] = true;
                for next in &neighbours[vertex as usize] {
                    seen[*next as usize] = true;
                }
            }
            for (vertex, root) in one_of.iter().enumerate() {
                if seen[*root as usize] {
                    grown.insert((at, vertex as u32));
                }
            }
        }
        self.selection = grown;
    }

    /// The selection moved, turned and scaled about its middle as `fit`
    /// says, in the scene's space. A vertex within `soft_radius` of the
    /// selection moves part of the way, all the way close to it and none at
    /// the radius. Kept for `undo`.
    fn transform_selection(&mut self, fit: &JointFit) -> Result<(), String> {
        let middle = self.selection_middle().ok_or("No vertex is selected.")?;
        let change = fit_about(fit, middle);
        let points = self.scene_vertices();
        let places = self.mesh_places();
        let chosen: Vec<Vec3> = (self.selection.iter())
            .filter_map(|&(mesh, vertex)| points.get(mesh)?.get(vertex as usize).copied())
            .collect();
        let radius = self.soft_radius;
        // The selected points, in cells as large as the radius, to find the
        // nearest quickly.
        let cell = |point: Vec3| (point / radius.max(1e-4)).floor().as_ivec3();
        let mut cells: std::collections::HashMap<IVec3, Vec<Vec3>> =
            std::collections::HashMap::new();
        if radius > 0.0 {
            for point in &chosen {
                cells.entry(cell(*point)).or_default().push(*point);
            }
        }
        let nearest = |point: Vec3| -> f32 {
            let at = cell(point);
            let mut best = f32::MAX;
            for x in -1..=1 {
                for y in -1..=1 {
                    for z in -1..=1 {
                        if let Some(found) = cells.get(&(at + IVec3::new(x, y, z))) {
                            for other in found {
                                best = best.min(other.distance(point));
                            }
                        }
                    }
                }
            }
            best
        };
        let before = self.copy_meshes();
        let selection = self.selection.clone();
        let placed = (self.parts.first_mut())
            .and_then(|part| part.scene.models.first_mut())
            .ok_or("no model is shown")?;
        for (at, mesh) in placed.ir.meshes.iter_mut().enumerate() {
            let place = places.get(at).copied().unwrap_or(Mat4::IDENTITY);
            let back = place.inverse();
            let whole = back * change * place;
            let turn = Mat3::from_mat4(whole);
            for (vertex, position) in mesh.positions.iter_mut().enumerate() {
                let share = if selection.contains(&(at, vertex as u32)) {
                    1.0
                } else if radius > 0.0 {
                    let scene = place.transform_point3(Vec3::from_array(*position));
                    let distance = nearest(scene);
                    if distance >= radius {
                        continue;
                    }
                    let near = 1.0 - (distance / radius).powi(2);
                    near * near
                } else {
                    continue;
                };
                let from = Vec3::from_array(*position);
                let to = whole.transform_point3(from);
                *position = from.lerp(to, share).to_array();
                if share >= 1.0
                    && let Some(normal) = mesh.normals.get_mut(vertex)
                {
                    *normal = (turn * Vec3::from_array(*normal))
                        .normalize_or(Vec3::Z)
                        .to_array();
                }
            }
        }
        self.remember(Undo::Mesh(before));
        self.mesh_edited = true;
        self.unsaved = true;
        self.recompose_in_place();
        Ok(())
    }

    /// The gizmo's drag of the selection ended: the selection moved as the
    /// drag left it.
    fn end_mesh_drag(&mut self) {
        if let Some(fit) = self.mesh_drag.take()
            && let Err(why) = self.transform_selection(&fit)
        {
            self.message = Some(why);
        }
    }

    /// Every triangle whose three corners are selected taken away. Kept for
    /// `undo`. What to say.
    fn delete_selected(&mut self) -> Result<String, String> {
        if self.selection.is_empty() {
            return Err("No vertex is selected.".into());
        }
        let before = self.copy_meshes();
        let selection = self.selection.clone();
        let placed = (self.parts.first_mut())
            .and_then(|part| part.scene.models.first_mut())
            .ok_or("no model is shown")?;
        let mut gone = 0;
        for (at, mesh) in placed.ir.meshes.iter_mut().enumerate() {
            let kept: Vec<u32> = (mesh.indices.as_chunks::<3>().0.iter())
                .filter(|corners| {
                    !corners
                        .iter()
                        .all(|corner| selection.contains(&(at, *corner)))
                })
                .flatten()
                .copied()
                .collect();
            gone += (mesh.indices.len() - kept.len()) / 3;
            mesh.indices = kept;
        }
        if gone == 0 {
            return Err("No triangle has all three corners selected.".into());
        }
        self.remember(Undo::Mesh(before));
        self.selection.clear();
        self.mesh_edited = true;
        self.unsaved = true;
        self.recompose_in_place();
        Ok(format!("Deleted {gone} triangles."))
    }

    /// The vertices whose places in the window (logical pixels) are inside
    /// the box from `a` to `b`, seen through the camera of the last frame.
    fn vertices_in_box(&self, a: Vec2, b: Vec2) -> Vec<(usize, u32)> {
        let Some((camera, eye)) = &self.camera else {
            return Vec::new();
        };
        let (low, high) = (a.min(b), a.max(b));
        let corner = viewport_corner(camera);
        let mut found = Vec::new();
        for (at, points) in self.scene_vertices().iter().enumerate() {
            for (vertex, point) in points.iter().enumerate() {
                if let Ok(spot) = camera.world_to_viewport(eye, game_to_bevy() * *point) {
                    let spot = spot + corner;
                    if spot.cmpge(low).all() && spot.cmple(high).all() {
                        found.push((at, vertex as u32));
                    }
                }
            }
        }
        found
    }

    /// What a click at `at` in the window (logical pixels) selects. On a
    /// triangle, the one nearest the camera: its corner, where the click is
    /// near one (`CORNER_SHARE`), or else all three of its corners. Off
    /// every triangle, the vertex nearest to the click within
    /// `VERTEX_NEAR`, if any.
    fn picked_at(&self, at: Vec2) -> Vec<(usize, u32)> {
        let Some((camera, eye)) = self.camera.as_ref() else {
            return Vec::new();
        };
        let Some(model) = self.editable_model() else {
            return Vec::new();
        };
        let corner = viewport_corner(camera);
        let from = eye.translation();
        let mut best: Option<(f32, usize, [u32; 3], [f32; 3])> = None;
        for (mesh_at, points) in self.scene_vertices().iter().enumerate() {
            let spots: Vec<Option<(Vec2, f32)>> = (points.iter())
                .map(|point| {
                    let seen = game_to_bevy() * *point;
                    let spot = camera.world_to_viewport(eye, seen).ok()?;
                    Some((spot + corner, from.distance(seen)))
                })
                .collect();
            let Some(mesh) = model.meshes.get(mesh_at) else {
                continue;
            };
            for corners in mesh.indices.as_chunks::<3>().0 {
                let Some([(a, da), (b, db), (c, dc)]) = (corners.iter())
                    .map(|corner| spots.get(*corner as usize).copied().flatten())
                    .collect::<Option<Vec<_>>>()
                    .and_then(|found| <[(Vec2, f32); 3]>::try_from(found).ok())
                else {
                    continue;
                };
                // Where the click lies in the triangle, as shares of its
                // corners. All three are 0 or more inside it.
                let area = (b - a).perp_dot(c - a);
                if area.abs() < 1e-6 {
                    continue;
                }
                let wb = (at - a).perp_dot(c - a) / area;
                let wc = (b - a).perp_dot(at - a) / area;
                let wa = 1.0 - wb - wc;
                if wa < 0.0 || wb < 0.0 || wc < 0.0 {
                    continue;
                }
                let depth = wa * da + wb * db + wc * dc;
                if best.is_none_or(|(known, ..)| depth < known) {
                    best = Some((depth, mesh_at, *corners, [wa, wb, wc]));
                }
            }
        }
        if let Some((_, mesh, corners, shares)) = best {
            let (most, share) = (shares.iter().enumerate())
                .max_by(|a, b| a.1.total_cmp(b.1))
                .map_or((0, 0.0), |(at, share)| (at, *share));
            return match share >= CORNER_SHARE {
                true => vec![(mesh, corners[most])],
                false => corners.iter().map(|corner| (mesh, *corner)).collect(),
            };
        }
        self.vertex_at(at).into_iter().collect()
    }

    /// The selection after a click that picked `picked` (`picked_at`).
    /// Without Shift, the picked vertices alone, or none where nothing was
    /// picked. With Shift, the picked vertices added, or taken away where
    /// all of them were selected already.
    fn click_select(&mut self, picked: Vec<(usize, u32)>, shift: bool) {
        if !shift {
            self.selection = picked.into_iter().collect();
        } else if picked.iter().all(|found| self.selection.contains(found)) {
            for found in &picked {
                self.selection.remove(found);
            }
        } else {
            self.selection.extend(picked);
        }
    }

    /// The vertex nearest to `at` in the window (logical pixels), within
    /// `VERTEX_NEAR`, the one nearest to the camera where several are.
    fn vertex_at(&self, at: Vec2) -> Option<(usize, u32)> {
        let (camera, eye) = self.camera.as_ref()?;
        let corner = viewport_corner(camera);
        let from = eye.translation();
        let mut best: Option<((usize, u32), f32, f32)> = None;
        for (mesh, points) in self.scene_vertices().iter().enumerate() {
            for (vertex, point) in points.iter().enumerate() {
                let seen = game_to_bevy() * *point;
                let Ok(spot) = camera.world_to_viewport(eye, seen) else {
                    continue;
                };
                let off = (spot + corner).distance(at);
                if off > VERTEX_NEAR {
                    continue;
                }
                let depth = from.distance(seen);
                let better = best.is_none_or(|(_, best_off, best_depth)| {
                    depth < best_depth - 0.01 || (depth < best_depth + 0.01 && off < best_off)
                });
                if better {
                    best = Some(((mesh, vertex as u32), off, depth));
                }
            }
        }
        best.map(|(found, ..)| found)
    }

    /// The `mesh` command, for editing the first model's mesh: `mesh edit
    /// on|off`, `mesh select all|none|linked|invert`, `mesh select at X Y`
    /// (what a click there picks, added), `mesh select near X Y
    /// Z RADIUS` (the scene's space, meters), `mesh select box X0 Y0 X1 Y1`
    /// (the window's logical pixels), `mesh move X Y Z`, `mesh turn x|y|z
    /// DEGREES`, `mesh scale FACTOR`, `mesh delete` and `mesh soft RADIUS`.
    /// What to say, if anything.
    fn mesh_command(&mut self, words: &[&str]) -> Result<Option<String>, String> {
        let number = |word: &str| {
            (word.parse::<f32>().ok())
                .filter(|value| value.is_finite())
                .ok_or(format!("{word} is not a number"))
        };
        match words {
            ["edit", "on"] => return self.set_editing(true).map(|()| None),
            ["edit", "off"] => return self.set_editing(false).map(|()| None),
            ["soft", radius] => {
                self.soft_radius = number(radius)?.clamp(0.0, 1.0);
                return Ok(None);
            }
            _ => {}
        }
        if !self.editing {
            return Err("Turn on mesh editing first (mesh edit on).".into());
        }
        let count = |view: &ModelView| {
            (view.editable_model()).map_or(Vec::new(), |model| {
                model
                    .meshes
                    .iter()
                    .map(|mesh| mesh.positions.len())
                    .collect()
            })
        };
        match words {
            ["select", "all"] => {
                self.selection = (count(self).iter().enumerate())
                    .flat_map(|(mesh, &vertices)| {
                        (0..vertices as u32).map(move |vertex| (mesh, vertex))
                    })
                    .collect();
            }
            ["select", "none"] => self.selection.clear(),
            ["select", "linked"] => self.select_linked(),
            ["select", "invert"] => {
                let all: std::collections::BTreeSet<(usize, u32)> =
                    (count(self).iter().enumerate())
                        .flat_map(|(mesh, &vertices)| {
                            (0..vertices as u32).map(move |vertex| (mesh, vertex))
                        })
                        .collect();
                self.selection = all.difference(&self.selection).copied().collect();
            }
            ["select", "near", x, y, z, radius] => {
                let at = Vec3::new(number(x)?, number(y)?, number(z)?);
                let radius = number(radius)?;
                for (mesh, points) in self.scene_vertices().iter().enumerate() {
                    for (vertex, point) in points.iter().enumerate() {
                        if point.distance(at) <= radius {
                            self.selection.insert((mesh, vertex as u32));
                        }
                    }
                }
            }
            ["select", "at", x, y] => {
                let picked = self.picked_at(Vec2::new(number(x)?, number(y)?));
                self.selection.extend(picked);
            }
            ["select", "box", x0, y0, x1, y1] => {
                let found = self.vertices_in_box(
                    Vec2::new(number(x0)?, number(y0)?),
                    Vec2::new(number(x1)?, number(y1)?),
                );
                self.selection.extend(found);
            }
            ["move", x, y, z] => {
                let fit = JointFit {
                    offset: [number(x)?, number(y)?, number(z)?],
                    ..JointFit::new("")
                };
                self.transform_selection(&fit)?;
            }
            ["turn", axis, degrees] => {
                let axis = match *axis {
                    "x" => Vec3::X,
                    "y" => Vec3::Y,
                    "z" => Vec3::Z,
                    other => return Err(format!("mesh turn: {other} is not x, y or z")),
                };
                let fit = JointFit {
                    turn: Quat::from_axis_angle(axis, number(degrees)?.to_radians()).to_array(),
                    ..JointFit::new("")
                };
                self.transform_selection(&fit)?;
            }
            ["scale", factor] => {
                let fit = JointFit {
                    scale: number(factor)?.clamp(0.01, 100.0),
                    ..JointFit::new("")
                };
                self.transform_selection(&fit)?;
            }
            ["delete"] => return self.delete_selected().map(Some),
            _ => {
                return Err(
                    "mesh: give edit on|off, select all|none|linked|invert|at|near|box, move, turn, \
                     scale, delete or soft"
                        .into(),
                );
            }
        }
        Ok(Some(format!(
            "{} vertices are selected.",
            self.selection.len()
        )))
    }

    /// Mesh editing turned on or off. Turning it on lets go of a pose and a
    /// clip, as the mesh is edited at rest, and shows the wireframe.
    fn set_editing(&mut self, on: bool) -> Result<(), String> {
        if on {
            let part = self.parts.first().ok_or("no model is shown")?;
            if !matches!(part.from, From::File { .. }) {
                return Err("Only a model from a file can be edited.".into());
            }
            let posed = self.hold.take().is_some() | self.clip.take().is_some();
            // The gizmo works on the selection, not on a joint picked before.
            self.joint = None;
            self.joint_drag = None;
            self.show_wireframe = true;
            self.wire_stale = true;
            if posed {
                self.recompose_in_place();
            }
        } else {
            self.selection.clear();
            self.mesh_drag = None;
        }
        self.editing = on;
        Ok(())
    }

    /// The first model's edited meshes written as its project's new source,
    /// the old one kept in the project's history, with the adjustment,
    /// hooks and joint fits kept (`ModelProject::replace_source`). The
    /// edited model is written in its own space with kjk's FBX writer, with
    /// the source's materials, maps, skeleton and weights. What to say.
    fn write_edits(&mut self) -> Result<String, String> {
        use model_edit::fbx::{Rig, RigMesh};
        let part = self.parts.first().ok_or("no model is shown")?;
        let project = part.project.clone().ok_or("no model project")?;
        let model = &part.scene.models.first().ok_or("no model is shown")?.ir;
        let source = model_edit::import(&project.source_path())?;
        if source.model.meshes.len() != model.meshes.len() {
            return Err("The project's source changed since it was shown. Open it again.".into());
        }
        // A skinned model keeps its skeleton: every node but the root and
        // the nodes the meshes hang on, each a bone. A model with no skin
        // has no skeleton, and its project's hooks are written instead.
        let skinned = model.meshes.iter().any(|mesh| mesh.skin.is_some());
        let mesh_nodes: std::collections::BTreeSet<usize> =
            model.meshes.iter().map(|mesh| mesh.node).collect();
        let has_children = |at: usize| model.nodes.iter().any(|node| node.parent == Some(at));
        let mut bone_of: Vec<Option<usize>> = vec![None; model.nodes.len()];
        let mut nodes = Vec::new();
        for (at, node) in model.nodes.iter().enumerate().skip(1) {
            if !skinned || (mesh_nodes.contains(&at) && !has_children(at)) {
                continue;
            }
            let parent = node
                .parent
                .and_then(|parent| bone_of.get(parent).copied().flatten());
            bone_of[at] = Some(nodes.len());
            nodes.push((node.name.clone(), parent, node.translation, node.rotation));
        }
        let meshes = (model.meshes.iter())
            .map(|mesh| {
                let world = model
                    .nodes
                    .get(mesh.node)
                    .map_or(Mat4::IDENTITY, |node| to_mat4(&node.world));
                let mut skin: Vec<(usize, Vec<(u32, f32)>)> = Vec::new();
                if let Some(found) = &mesh.skin {
                    for (vertex, (joints, weights)) in found
                        .vertex_joints
                        .iter()
                        .zip(&found.vertex_weights)
                        .enumerate()
                    {
                        for slot in 0..4 {
                            if weights[slot] <= 0.0 {
                                continue;
                            }
                            let Some(node) = found.joints.get(usize::from(joints[slot])) else {
                                continue;
                            };
                            let Some(bone) = bone_of.get(*node).copied().flatten() else {
                                continue;
                            };
                            match skin.iter_mut().find(|(known, _)| *known == bone) {
                                Some((_, moved)) => moved.push((vertex as u32, weights[slot])),
                                None => skin.push((bone, vec![(vertex as u32, weights[slot])])),
                            }
                        }
                    }
                }
                RigMesh {
                    positions: (mesh.positions.iter())
                        .map(|point| world.transform_point3(Vec3::from_array(*point)).to_array())
                        .collect(),
                    normals: (mesh.normals.iter())
                        .map(|normal| {
                            world
                                .transform_vector3(Vec3::from_array(*normal))
                                .normalize_or(Vec3::Z)
                                .to_array()
                        })
                        .collect(),
                    skin,
                    triangles: Some(mesh.indices.as_chunks::<3>().0.to_vec()),
                    added: Vec::new(),
                }
            })
            .collect();
        // The body's own clips and animation scale go with it, or saving a
        // mesh edit would lose a clip brought in from Blender.
        let clips: Vec<std::sync::Arc<asset_odyssey::anim::AnimationIr>> =
            (source.model.animations.iter().cloned())
                .map(std::sync::Arc::new)
                .collect();
        let rig = Rig {
            nodes,
            supermodel: source.supermodel.clone(),
            animation_root: source.animation_root.clone(),
            animation_scale: source.model.animation_scale,
            takes: model_edit::fbx::takes_of(&source.model, &clips),
            meshes,
        };
        // The edited model is written in its own space: the adjustment stays
        // in the project, and would otherwise be applied twice.
        let mut unadjusted = project.clone();
        unadjusted.adjust = Default::default();
        let files = model_edit::fbx::project_files_with(&unadjusted, Some(&rig))?;
        let folder = project.folder.join("edit-out");
        std::fs::create_dir_all(&folder)
            .map_err(|error| format!("{}: {error}", folder.display()))?;
        let mut written = Vec::new();
        for (name, bytes) in &files {
            let path = folder.join(name);
            std::fs::write(&path, bytes).map_err(|error| format!("{}: {error}", path.display()))?;
            written.push(path);
        }
        let (fbx, textures) = written.split_first().ok_or("nothing was written")?;
        // The written model must read back before it takes the old one's
        // place: a model with every face deleted does not.
        model_edit::import(fbx).map_err(|why| format!("The edited mesh cannot be saved. {why}"))?;
        let mut project = project;
        let history = project.replace_source(fbx, textures)?;
        // The files were copied into the project's source folder.
        let _ = std::fs::remove_dir_all(&folder);
        let name = project.name.clone();
        let mut part = Part::from_project(&name)?;
        part.hung_on = self.parts[0].hung_on;
        self.parts[0] = part;
        self.mesh_edited = false;
        // The model was read again from the new source: the copies of its
        // meshes from before may not match it.
        self.undo.retain(|was| !matches!(was, Undo::Mesh(_)));
        self.selection.clear();
        self.recompose_in_place();
        Ok(format!(
            "The edited mesh is the project's source now. The old source is kept in {history}."
        ))
    }

    /// The `bones` command: `bones on` draws the bones of each body shown,
    /// and `bones off` stops.
    fn bones_command(&mut self, words: &[&str]) -> Result<(), String> {
        self.show_bones = match words {
            ["on"] => true,
            ["off"] => false,
            _ => return Err("bones: give on or off".into()),
        };
        Ok(())
    }

    /// The character holding the first model in its right hand, posed as
    /// `held` says, or none while no character holds it.
    fn compose_held(&self) -> Option<LoadedScene> {
        let (holder, (locals, _), part) = (
            self.holder.as_ref()?,
            self.held.as_ref()?,
            self.parts.first()?,
        );
        let mut body = holder.scene.models.first()?.clone();
        for (node, (at, turn)) in body.ir.nodes.iter_mut().zip(locals) {
            node.translation = at.to_array();
            node.rotation = turn.to_array();
        }
        let mut scene = LoadedScene {
            name: format!("{} held by {}", part.name, holder.scene.name),
            textures: holder.scene.textures.clone(),
            missing: holder.scene.missing.clone(),
            ..LoadedScene::default()
        };
        scene.models.push(body);
        scene
            .models
            .extend(holder.scene.models.iter().skip(1).cloned());
        for placed in &part.scene.models {
            let mut placed = placed.clone();
            placed.offset = [0.0; 3];
            placed.hook = Some((0, holder.hand));
            placed.hook_local = placed.attach.take();
            scene.models.push(placed);
        }
        for (name, texture) in &part.scene.textures {
            (scene.textures.entry(name.clone())).or_insert_with(|| texture.clone());
        }
        scene.missing.extend(part.scene.missing.iter().cloned());
        scene.ambient = part.scene.ambient;
        Some(scene)
    }

    /// The `hold` command: `hold off` lets go of the model, and `hold
    /// ready`, `hold aimed`, `hold firing` or `hold walking` puts it in the
    /// character's right hand, standing ready, aiming, at a shot's kick, or
    /// walking with it ready. A body shown first is posed itself
    /// (`pose_bodies`). `rifle` or `pistol` after it says how the gun is
    /// held. Without it the grip is kept, or guessed from the model's
    /// length (`guessed_grip`).
    fn hold_command(&mut self, words: &[&str]) -> Result<(), String> {
        if self.editing && words != ["off"] {
            return Err(EDITING_AT_REST.into());
        }
        let (stance, grip) = match words {
            ["off"] => {
                if self.hold.take().is_some() {
                    self.recompose();
                }
                return Ok(());
            }
            [stance, rest @ ..] if rest.len() <= 1 => (*stance, rest.first().copied()),
            _ => {
                return Err(
                    "hold: give off, ready, aimed, firing, walking or running, then rifle or pistol".into(),
                );
            }
        };
        let stance = match stance {
            "ready" => Stance::Ready,
            "aimed" => Stance::Aimed,
            "firing" => Stance::Shot,
            "walking" => Stance::Walking,
            "running" => Stance::Running,
            other => {
                return Err(format!(
                    "hold {other}: give off, ready, aimed, firing, walking or running"
                ));
            }
        };
        let grip = match grip {
            Some("rifle") => Grip::Rifle,
            Some("pistol") => Grip::Pistol,
            Some(other) => return Err(format!("hold: {other} is not rifle or pistol")),
            None => match self.hold {
                Some((grip, _)) => grip,
                None => self.guessed_grip(),
            },
        };
        self.hold = Some((grip, stance));
        self.clip = None;
        self.clip_time = 0.0;
        self.clip_playing = true;
        self.message = None;
        self.recompose();
        match self.hold {
            Some(_) => Ok(()),
            None => {
                Err((self.message.take())
                    .unwrap_or_else(|| "Failed to pose the character".to_string()))
            }
        }
    }

    /// A rifle's grip for a model at least `RIFLE_LENGTH` long, a pistol's
    /// for a shorter one.
    fn guessed_grip(&self) -> Grip {
        let longest = (self.parts.first()).map_or(0.0, |part| part.facts.size().max_element());
        if longest >= RIFLE_LENGTH {
            Grip::Rifle
        } else {
            Grip::Pistol
        }
    }

    fn stop_comparing(&mut self) {
        self.message = None;
        if self.parts.len() > 1 {
            self.parts.truncate(1);
            self.parts[0].hung_on = None;
            self.recompose();
        }
    }

    /// The compared model at `at` (not the first) taken away.
    fn remove_part(&mut self, at: usize) -> Result<(), String> {
        if at == 0 || at >= self.parts.len() {
            return Err("Only a compared model can be removed.".into());
        }
        self.parts.remove(at);
        for part in &mut self.parts {
            part.hung_on = match part.hung_on {
                Some(body) if body == at => None,
                Some(body) if body > at => Some(body - 1),
                other => other,
            };
        }
        self.message = None;
        self.recompose();
        Ok(())
    }

    /// The model at `at` made the first, the one the panel's tabs, the
    /// gizmo, the mesh editing, the rig and Save work on. The others keep
    /// their order after it, and a model hung on a body stays hung on it.
    /// Refused while the first model has changes not saved, as they belong
    /// to it.
    fn make_active(&mut self, at: usize) -> Result<(), String> {
        if at >= self.parts.len() {
            return Err(format!("No model is number {}.", at + 1));
        }
        if at == 0 {
            return Ok(());
        }
        if self.rigging.is_some() {
            return Err(RIGGING_NOW.into());
        }
        if self.has_changes() {
            let name = self.parts[0].shown();
            return Err(format!(
                "Save or undo the changes to {name} first. The changes belong to it."
            ));
        }
        let part = self.parts.remove(at);
        self.parts.insert(0, part);
        for part in &mut self.parts {
            part.hung_on = part.hung_on.map(|body| match body {
                body if body == at => 0,
                body if body < at => body + 1,
                body => body,
            });
        }
        let _ = self.set_editing(false);
        self.undo.clear();
        self.drag = None;
        self.joint = None;
        self.joint_drag = None;
        self.picking = None;
        self.name_for = None;
        self.project_typed.clear();
        if let Some(at) = self.adjustable() {
            self.scale_typed = self.parts[at].adjust.scale;
        }
        self.load_export();
        self.message = None;
        self.recompose();
        Ok(())
    }

    /// The compared model named `name` taken away: the last of that name,
    /// by its short name or its whole name.
    fn uncompare(&mut self, name: &str) -> Result<(), String> {
        let at = self.find_part(name)?;
        self.remove_part(at)
    }

    fn set_layout(&mut self, layout: Layout) {
        if self.layout != layout {
            self.layout = layout;
            if self.parts.len() > 1 {
                self.recompose();
            }
        }
    }
}

/// Adds the viewer to the game's app. `headless` is a run without a
/// window.
pub fn install(app: &mut App, mut view: ModelView, headless: bool) {
    view.catalog = Catalog::start();
    view.headless = headless;
    view.link = crate::agent::WindowLink::from_env(headless);
    app.insert_resource(view)
        .insert_resource(kjk_game::rolloff::LightingMode::Enhanced)
        // The viewer moves the camera itself (`orbit`).
        .insert_resource(FlyControls {
            keys_need_look: true,
            paused: true,
            keys: None,
        })
        .insert_resource(bevy_egui::EguiGlobalSettings {
            auto_create_primary_context: false,
            ..default()
        })
        .add_plugins(EguiPlugin::default())
        .add_systems(Startup, crate::ui::egui_writes_gamma)
        .add_systems(
            Update,
            (
                crate::ui::attach_egui,
                commands,
                rebuild,
                grid,
                hook_markers,
                pick_clicks,
                joint_clicks,
                edit_clicks,
                wire_lines,
                clip_clock,
                play_motion,
                follow_bones,
                gizmo_keys,
                drag_model,
                orbit,
                fit_viewport,
                place_camera,
            )
                .chain(),
        )
        .add_systems(EguiPrimaryContextPass, window)
        .add_systems(
            Update,
            (publish, link, back_to_picker, export_done, watch_blender, close_requests),
        )
        .add_systems(Last, take_shot);
}

/// After a change of models or of layout: the scene composed for it shown
/// in the place of the old one (`recompose`), and the grid built again.
fn rebuild(mut view: ResMut<ModelView>, mut commands: Commands) {
    view.catalog.take();
    let Some(scene) = view.pending.take() else {
        return;
    };
    view.grid_stale = true;
    commands.insert_resource(SceneContent(Box::new(scene)));
}

/// A line of the grid or of an axis.
#[derive(Component)]
struct GridLine;

/// The lines of a hook's marker.
#[derive(Component)]
struct HookMarker;

/// Each hook of the model from a file marked by three short orange lines
/// crossing at its point, along X, Y and Z, each `MARKER_SIZE` of the shown
/// box's largest side long (at least 2 cm). A compared game model's origin
/// is marked the same way in cyan (`compared_origins`). The panel names
/// each marker beside it (`hook_labels`).
fn hook_markers(
    mut view: ResMut<ModelView>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    old: Query<Entity, With<HookMarker>>,
) {
    if !std::mem::take(&mut view.markers_stale) {
        return;
    }
    for marker in &old {
        commands.entity(marker).despawn();
    }
    let half = (view.shown.size().max_element() * MARKER_SIZE).max(0.02) / 2.0;
    for (marks, color, name) in [
        (view.shown_hooks(), HOOK_COLOR, "model view hooks"),
        (view.compared_origins(), GRIP_COLOR, "model view grips"),
    ] {
        if marks.is_empty() {
            continue;
        }
        let mut points = Vec::new();
        for (_, at) in &marks {
            for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
                points.push((*at - axis * half).to_array());
                points.push((*at + axis * half).to_array());
            }
        }
        let mesh = Mesh::new(PrimitiveTopology::LineList, default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points);
        let [r, g, b] = color;
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb_u8(r, g, b),
                unlit: true,
                ..default()
            })),
            Transform::from_rotation(game_to_bevy()),
            Name::new(name),
            HookMarker,
        ));
    }
}

/// Each hook's name, beside its marker in the view. `view_rect` is the part
/// of the window the panel leaves free: a name behind the panel is not
/// drawn over it.
fn hook_labels(
    ctx: &egui::Context,
    view: &ModelView,
    cameras: &Query<(&Camera, &GlobalTransform), With<FlyCamera>>,
    view_rect: egui::Rect,
) {
    let Ok((camera, eye)) = cameras.single() else {
        return;
    };
    let painter = ctx
        .layer_painter(egui::LayerId::new(
            egui::Order::Background,
            egui::Id::new("hook labels"),
        ))
        .with_clip_rect(view_rect);
    let hooks = (view.shown_hooks().into_iter()).map(|(name, at)| (name, at, HOOK_COLOR));
    let grips = (view.compared_origins().into_iter()).map(|(name, at)| (name, at, GRIP_COLOR));
    for (name, at, [r, g, b]) in hooks.chain(grips) {
        if let Ok(spot) = camera.world_to_viewport(eye, game_to_bevy() * at) {
            let spot = spot + viewport_corner(camera);
            painter.text(
                egui::pos2(spot.x + 6.0, spot.y - 6.0),
                egui::Align2::LEFT_BOTTOM,
                name,
                egui::FontId::proportional(13.0),
                egui::Color32::from_rgb(r, g, b),
            );
        }
    }
}

/// The bones of each body shown, while `bones on`: a dot at each joint and
/// a line to the joint it hangs from, drawn over the models. The first
/// model's bones are yellow, a compared model's cyan. `view_rect` is the
/// part of the window the panel leaves free.
fn bone_lines(
    ctx: &egui::Context,
    view: &ModelView,
    cameras: &Query<(&Camera, &GlobalTransform), With<FlyCamera>>,
    view_rect: egui::Rect,
) {
    if !view.show_bones {
        return;
    }
    let Ok((camera, eye)) = cameras.single() else {
        return;
    };
    let painter = ctx
        .layer_painter(egui::LayerId::new(
            egui::Order::Background,
            egui::Id::new("bones"),
        ))
        .with_clip_rect(view_rect);
    let corner = viewport_corner(camera);
    let fits = view.shown_fits();
    for bones in &view.bones {
        let [r, g, b] = if bones.first { BONE_COLOR } else { GRIP_COLOR };
        let color = egui::Color32::from_rgb(r, g, b);
        let joints = bones.joints(if bones.first { &fits } else { &[] });
        let spots: Vec<Option<egui::Pos2>> = (joints.iter())
            .map(|joint| {
                let spot = camera
                    .world_to_viewport(eye, game_to_bevy() * joint.at)
                    .ok()?;
                let spot = spot + corner;
                Some(egui::pos2(spot.x, spot.y))
            })
            .collect();
        for (joint, spot) in joints.iter().zip(&spots) {
            let above = joint.parent.and_then(|parent| spots[parent]);
            if let (Some(spot), Some(above)) = (spot, above) {
                painter.line_segment([*spot, above], egui::Stroke::new(2.0, color));
            }
        }
        for (joint, spot) in joints.iter().zip(&spots) {
            let Some(spot) = spot else {
                continue;
            };
            let picked = bones.first && view.joint.as_deref() == Some(joint.name.as_str());
            if picked {
                painter.circle_filled(*spot, 6.0, egui::Color32::WHITE);
                painter.text(
                    egui::pos2(spot.x + 8.0, spot.y - 8.0),
                    egui::Align2::LEFT_BOTTOM,
                    &joint.name,
                    egui::FontId::proportional(13.0),
                    egui::Color32::WHITE,
                );
            } else {
                painter.circle_filled(*spot, 3.0, color);
            }
        }
    }
}

/// The grid on the ground (Z = 0), with a line every meter, a line every
/// 10 centimeters for small models, and the X, Y and Z axes from the
/// origin in red, green and blue. It reaches a meter past every model
/// shown on every side.
fn grid(
    mut view: ResMut<ModelView>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    old: Query<Entity, With<GridLine>>,
) {
    if !std::mem::take(&mut view.grid_stale) {
        return;
    }
    for line in &old {
        commands.entity(line).despawn();
    }
    let facts = &view.shown;
    let reach = [facts.min.x, facts.min.y, facts.max.x, facts.max.y]
        .iter()
        .fold(0.0f32, |reach, value| reach.max(value.abs()))
        .ceil()
        + 1.0;
    let size = facts.size();
    let fine = size.x.max(size.y).max(size.z) < FINE_GRID_BELOW;
    let lines = |step: f32, skip_meters: bool| -> Vec<[f32; 3]> {
        let count = (reach / step).round() as i32;
        let mut points = Vec::new();
        for at in -count..=count {
            let along = at as f32 * step;
            // A fine line where a meter line already is would be drawn twice.
            if skip_meters && (along.fract().abs() < 1e-4) {
                continue;
            }
            points.extend([[along, -reach, 0.0], [along, reach, 0.0]]);
            points.extend([[-reach, along, 0.0], [reach, along, 0.0]]);
        }
        points
    };
    let mut add = |points: Vec<[f32; 3]>, color: Color| {
        if points.is_empty() {
            return;
        }
        let mesh = Mesh::new(PrimitiveTopology::LineList, default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points);
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: color,
                unlit: true,
                ..default()
            })),
            Transform::from_rotation(game_to_bevy()),
            Name::new("model view grid"),
            GridLine,
        ));
    };
    if fine {
        add(lines(0.1, true), Color::srgb(0.22, 0.22, 0.22));
    }
    add(lines(1.0, false), Color::srgb(0.42, 0.42, 0.42));
    let axis = (size.max_element() * 0.6).max(0.25);
    for (end, color) in [
        ([axis, 0.0, 0.0], Color::srgb(0.85, 0.2, 0.2)),
        ([0.0, axis, 0.0], Color::srgb(0.25, 0.75, 0.25)),
        ([0.0, 0.0, axis], Color::srgb(0.25, 0.4, 0.9)),
    ] {
        add(vec![[0.0; 3], end], color);
    }
}

/// The mouse moves the camera, unless the pointer is over a panel. F frames
/// the model again, unless a panel has the keys.
fn orbit(
    mut view: ResMut<ModelView>,
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
) {
    let view = &mut *view;
    if !view.keys_on_panel && keys.just_pressed(KeyCode::KeyF) {
        view.orbit = view.framing();
    }
    if view.pointer_on_panel || view.gizmo_busy {
        return;
    }
    let editing = view.editing;
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    let orbit = &mut view.orbit;
    let delta = motion.delta;
    if buttons.pressed(MouseButton::Left) && (!editing || alt) {
        orbit.yaw -= delta.x * TURN_PER_PIXEL;
        orbit.pitch = (orbit.pitch + delta.y * TURN_PER_PIXEL).clamp(-STEEPEST, STEEPEST);
    } else if buttons.any_pressed([MouseButton::Right, MouseButton::Middle]) {
        // The camera's right and up, in game space.
        let forward = (orbit.target - orbit.eye()).normalize_or_zero();
        let right = forward.cross(Vec3::Z).normalize_or_zero();
        let up = right.cross(forward);
        let step = orbit.distance * PAN_PER_PIXEL;
        orbit.target += (-right * delta.x + up * delta.y) * step;
    }
    let steps = match scroll.unit {
        MouseScrollUnit::Line => scroll.delta.y,
        MouseScrollUnit::Pixel => scroll.delta.y / PIXELS_PER_STEP,
    };
    if steps != 0.0 {
        orbit.distance = (orbit.distance * ZOOM_PER_STEP.powf(steps)).clamp(NEAREST, FURTHEST);
    }
}

/// The gizmo on the model from a file, in the part of the window the panel
/// leaves free (`free`). It stands at the model's origin, its axes along
/// the axes the model is shown in: the scene's, or those of the hand that
/// holds it. A drag moves, turns or scales the model about that origin, as
/// `Drag` says. The gizmo is fed the pointer itself rather than through an
/// egui widget, so a drag elsewhere in the view still turns the camera.
fn gizmo_in_view(
    ctx: &egui::Context,
    view: &mut ModelView,
    cameras: &Query<(&Camera, &GlobalTransform), With<FlyCamera>>,
    free: egui::Rect,
) {
    view.gizmo_busy = false;
    let (Some(tool), Some(at), Ok((camera, eye))) =
        (view.gizmo_tool, view.adjustable(), cameras.single())
    else {
        view.drag = None;
        return;
    };
    if view.held.is_some() && at != 0 {
        return;
    }
    // The picked joint, while the bones are shown and no body is posed: the
    // place it would stand at without its own fit, in the scene, and its
    // fit as the gizmo starts from.
    let picked = (view.joint.clone())
        .filter(|_| view.show_bones && view.posed.is_empty() && at == 0 && !view.editing)
        .and_then(|joint| {
            let bones = view.first_bones()?;
            let others: Vec<JointFit> = (view.shown_fits().into_iter())
                .filter(|fit| !fit.joint.eq_ignore_ascii_case(&joint))
                .collect();
            let node = bones.node_of(&joint)?;
            let worlds = model_edit::rig::fitted_worlds(&bones.nodes, &bones.worlds, &others);
            let base = bones.place * Mat4::from_translation(worlds[node].w_axis.truncate());
            let fit = view
                .joint_drag
                .clone()
                .unwrap_or_else(|| view.fit_of(&joint));
            Some((base, fit))
        });
    // The selection of the mesh being edited: its middle in the scene, and
    // the move, turn and scale the gizmo starts from.
    let picked = picked.or_else(|| {
        if !view.editing || at != 0 || view.selection.is_empty() {
            return None;
        }
        let middle = view.selection_middle()?;
        let fit = view.mesh_drag.clone().unwrap_or_else(|| JointFit::new(""));
        Some((
            view.part_frame(0).inverse() * Mat4::from_translation(middle),
            fit,
        ))
    });
    // While the mesh is edited, the gizmo works on the selection only: with
    // nothing selected, it is not shown, and the model does not move.
    if view.editing && picked.is_none() {
        view.drag = None;
        return;
    }
    let modes = tool.modes();
    // The gizmo keeps the handles of the modes it had before
    // (transform-gizmo 0.11): a change of modes makes a new one.
    if view.gizmo_modes != Some(modes) {
        view.gizmo = Gizmo::default();
        view.gizmo_modes = Some(modes);
    }
    let to_bevy = Mat4::from_quat(game_to_bevy());
    let frame = match &picked {
        Some((base, _)) => view.part_frame(at) * *base,
        None => view.part_frame(at),
    };
    let seen = eye.to_matrix().inverse() * to_bevy * frame;
    let drawn_on = camera
        .logical_viewport_rect()
        .map(|area| {
            egui::Rect::from_min_max(
                egui::pos2(area.min.x, area.min.y),
                egui::pos2(area.max.x, area.max.y),
            )
        })
        .unwrap_or(free);
    view.gizmo.update_config(GizmoConfig {
        view_matrix: crate::ui::rows(seen),
        projection_matrix: crate::ui::rows(camera.clip_from_view()),
        viewport: drawn_on,
        modes,
        orientation: GizmoOrientation::Global,
        snapping: view.snapping,
        snap_distance: SNAP_M,
        snap_angle: SNAP_DEG.to_radians(),
        snap_scale: SNAP_SCALE,
        pixels_per_point: ctx.pixels_per_point(),
        ..GizmoConfig::default()
    });
    let (adjust, offset) = match &view.drag {
        Some(drag) => (drag.now, drag.offset),
        None => (view.parts[at].adjust, Vec3::ZERO),
    };
    let given = match &picked {
        Some((_, fit)) => GizmoTransform::from_scale_rotation_translation(
            bevy::math::DVec3::splat(f64::from(fit.scale)),
            bevy::math::DQuat::from_array(fit.turn.map(f64::from)),
            Vec3::from_array(fit.offset).as_dvec3(),
        ),
        None => GizmoTransform::from_scale_rotation_translation(
            bevy::math::DVec3::splat(f64::from(adjust.scale)),
            bevy::math::DQuat::from_array(adjust.turn.to_array().map(f64::from)),
            offset.as_dvec3(),
        ),
    };
    let (cursor, pressed, down) = ctx.input(|input| {
        (
            input.pointer.hover_pos(),
            input.pointer.primary_pressed(),
            input.pointer.primary_down(),
        )
    });
    // With no pointer in the window, a point outside it: nothing is hovered.
    let cursor = cursor.unwrap_or(egui::pos2(-1.0, -1.0));
    let result = view.gizmo.update(
        GizmoInteraction {
            cursor_pos: (cursor.x, cursor.y),
            hovered: !view.pointer_on_panel && free.contains(cursor),
            drag_started: pressed,
            dragging: down,
        },
        &[given],
    );
    let drawn = view.gizmo.draw();
    egui::Painter::new(ctx.clone(), egui::LayerId::background(), free).add(egui::Mesh {
        indices: drawn.indices,
        vertices: (drawn.vertices.into_iter().zip(drawn.colors))
            .map(|(at, [r, g, b, a])| egui::epaint::Vertex {
                pos: at.into(),
                uv: egui::Pos2::default(),
                color: egui::Rgba::from_rgba_premultiplied(r, g, b, a).into(),
            })
            .collect(),
        ..Default::default()
    });
    let moved = result.and_then(|(_, moved)| moved.first().copied());
    if view.editing
        && let Some((_, fit)) = &picked
    {
        match moved {
            Some(moved) => {
                let [x, y, z] = [moved.rotation.v.x, moved.rotation.v.y, moved.rotation.v.z];
                let turn = Quat::from_xyzw(x as f32, y as f32, z as f32, moved.rotation.s as f32);
                view.mesh_drag = Some(JointFit {
                    turn: turn.normalize().to_array(),
                    offset: [
                        moved.translation.x,
                        moved.translation.y,
                        moved.translation.z,
                    ]
                    .map(|value| value as f32),
                    scale: (moved.scale.x as f32).clamp(0.01, 100.0),
                    ..fit.clone()
                });
            }
            None if view.mesh_drag.is_some() && !down => view.end_mesh_drag(),
            None => {}
        }
        view.gizmo_busy = view.gizmo.is_focused() || view.mesh_drag.is_some();
        return;
    }
    if let Some((_, fit)) = picked {
        match moved {
            Some(moved) => {
                let [x, y, z] = [moved.rotation.v.x, moved.rotation.v.y, moved.rotation.v.z];
                let turn = Quat::from_xyzw(x as f32, y as f32, z as f32, moved.rotation.s as f32);
                view.joint_drag = Some(JointFit {
                    turn: turn.normalize().to_array(),
                    offset: [
                        moved.translation.x,
                        moved.translation.y,
                        moved.translation.z,
                    ]
                    .map(|value| value as f32),
                    scale: (moved.scale.x as f32).clamp(0.1, 10.0),
                    ..fit
                });
            }
            None if view.joint_drag.is_some() && !down => view.end_joint_drag(),
            None => {}
        }
        view.gizmo_busy = view.gizmo.is_focused() || view.joint_drag.is_some();
        return;
    }
    match moved {
        Some(moved) => {
            let start = view.drag.map_or(view.parts[at].adjust, |drag| drag.start);
            let scale = (moved.scale.x as f32).clamp(0.001, MOST_SCALE);
            let [x, y, z] = [moved.rotation.v.x, moved.rotation.v.y, moved.rotation.v.z];
            let turn = Quat::from_xyzw(x as f32, y as f32, z as f32, moved.rotation.s as f32);
            let offset = Vec3::new(
                moved.translation.x as f32,
                moved.translation.y as f32,
                moved.translation.z as f32,
            );
            view.drag = Some(Drag {
                start,
                offset,
                now: Adjust {
                    origin: start.origin,
                    turn: turn.normalize(),
                    scale,
                },
            });
        }
        None if view.drag.is_some() && !down => view.end_drag(),
        None => {}
    }
    view.gizmo_busy = view.gizmo.is_focused() || view.drag.is_some();
}

/// While the gizmo is dragged: the model from a file placed where the drag
/// has it, without building the scene again. The scene is built again once
/// the drag ends (`ModelView::end_drag`).
fn drag_model(view: Res<ModelView>, mut roots: Query<(&Name, &mut Transform), With<SceneModel>>) {
    let (Some(drag), Some(at)) = (&view.drag, view.adjustable()) else {
        return;
    };
    let part = &view.parts[at];
    // A model the hand holds hangs under the hand's node: its place is in
    // the hand's space already.
    // A hung model hangs under its body's node: its place is in that node's
    // space already.
    let outer = match (&view.held, view.hung_body(at)) {
        (Some(_), _) | (None, Some(_)) => Mat4::IDENTITY,
        (None, None) => Mat4::from_translation(view.shift(at)),
    };
    let placed =
        Transform::from_matrix(outer * Mat4::from_translation(drag.offset) * drag.now.matrix());
    for (name, mut transform) in &mut roots {
        if (part.scene.models.iter()).any(|model| model.ir.name == name.as_str()) {
            *transform = placed;
        }
    }
}

/// The file Blender was opened with, checked once a second. Once the
/// export that wrote it has ended, its size and time are taken as they
/// are. A later change, seen the same at two checks in a row, is Blender's
/// save: the panel then offers to import it.
fn watch_blender(mut view: ResMut<ModelView>, time: Res<Time>) {
    let now = time.elapsed_secs_f64();
    let exporting = view.exporting.is_some();
    let Some(watch) = &mut view.watch else {
        return;
    };
    if exporting || now - watch.checked < 1.0 {
        return;
    }
    watch.checked = now;
    let Some(state) = std::fs::metadata(&watch.file)
        .ok()
        .and_then(|meta| Some((meta.modified().ok()?, meta.len())))
    else {
        return;
    };
    match watch.seen {
        None => watch.seen = Some(state),
        Some(seen) if seen == state => watch.before = None,
        Some(_) if watch.before == Some(state) => {
            watch.seen = Some(state);
            watch.before = None;
            watch.changed = true;
        }
        Some(_) => watch.before = Some(state),
    }
}

/// An export on its own thread ended: what it says becomes the panel's
/// message.
fn export_done(mut view: ResMut<ModelView>) {
    let ended = (view.exporting.as_ref()).and_then(|done| done.lock().ok()?.try_recv().ok());
    let Some(result) = ended else {
        return;
    };
    view.exporting = None;
    let rigged = view.rigging.take();
    let said = match (result, rigged) {
        (Ok(said), Some((name, head))) => match Part::from_project(&name) {
            Ok(part) => {
                view.parts[0] = part;
                view.undo.clear();
                // The rig wrote the project, with the changes it was made
                // from.
                view.unsaved = false;
                // A new head is shown hung on the rigged body, in the place
                // of the head project shown before.
                let mut said = said;
                if let Some(head) = head {
                    let shown = (view.parts.iter().enumerate().skip(1)).position(|(_, part)| {
                        part.project
                            .as_ref()
                            .is_some_and(|project| project.name == head)
                    });
                    if let Some(at) = shown {
                        view.parts.remove(at + 1);
                    }
                    match Part::from_project(&head) {
                        Ok(mut part) if view.parts.len() < MOST_MODELS => {
                            part.hung_on = Some(0);
                            view.parts.push(part);
                        }
                        Ok(_) => said.push_str(&format!(
                            " The head is not shown, as {MOST_MODELS} models are shown already."
                        )),
                        Err(why) => said.push_str(&format!(" Failed to show the head: {why}")),
                    }
                }
                view.recompose();
                said
            }
            Err(why) => format!("{said} Failed to read the project again: {why}"),
        },
        (Ok(said), None) => said,
        (Err(why), Some(_)) => format!("Failed to rig: {why}"),
        (Err(why), None) => format!("Failed to export: {why}"),
    };
    view.message = Some(said);
}

/// The gizmo's keys, as the level editor's: Q turns it off, W moves, E
/// turns and R scales. Ctrl+Z takes back the last adjustment.
fn gizmo_keys(mut view: ResMut<ModelView>, keys: Res<ButtonInput<KeyCode>>) {
    if view.keys_on_panel || view.adjustable().is_none() {
        return;
    }
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    if ctrl {
        if keys.just_pressed(KeyCode::KeyZ)
            && let Err(why) = view.undo()
        {
            view.message = Some(why);
        }
        return;
    }
    for (key, tool) in [
        (KeyCode::KeyQ, None),
        (KeyCode::KeyW, Some(GizmoTool::Move)),
        (KeyCode::KeyE, Some(GizmoTool::Rotate)),
        (KeyCode::KeyR, Some(GizmoTool::Scale)),
    ] {
        if keys.just_pressed(key) {
            view.gizmo_tool = tool;
            view.drag = None;
        }
    }
}

/// While the viewer waits for a pick: a click on the model (the left
/// button pressed and let go within `CLICK_MOST` pixels) sets what is
/// picked there, and Esc stops waiting. The camera and the window's scale
/// factor are kept each frame for `ModelView::pick_at`.
fn pick_clicks(
    mut view: ResMut<ModelView>,
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<FlyCamera>>,
) {
    let view = &mut *view;
    view.camera = cameras
        .single()
        .ok()
        .map(|(camera, eye)| (camera.clone(), *eye));
    let window = windows.single().ok();
    if let Some(window) = window {
        view.scale_factor = window.scale_factor();
    }
    if view.picking.is_none() {
        view.pressed_at = None;
        return;
    }
    if !view.keys_on_panel && keys.just_pressed(KeyCode::Escape) {
        view.picking = None;
        return;
    }
    let cursor = window.and_then(Window::cursor_position);
    if buttons.just_pressed(MouseButton::Left) {
        view.pressed_at = cursor.filter(|_| !view.pointer_on_panel && !view.gizmo_busy);
    }
    if buttons.just_released(MouseButton::Left)
        && let (Some(pressed), Some(cursor)) = (view.pressed_at.take(), cursor)
        && pressed.distance(cursor) <= CLICK_MOST
        && let Some(picked) = view.picking.clone()
    {
        match view.pick_at(&picked, cursor) {
            Ok(said) => {
                view.message = Some(said);
                view.picking = None;
            }
            Err(why) => view.message = Some(why),
        }
    }
}

/// The chosen clip's clock: it runs while the clip plays, and every body's
/// clip is held at it (`console::AnimationTime`, which the scene's clips
/// are posed by). With no clip, the scene runs with the clock again.
fn clip_clock(
    mut view: ResMut<ModelView>,
    time: Res<Time>,
    mut held: ResMut<console::AnimationTime>,
) {
    let Some(length) = view.motion_length() else {
        if held.0.is_some() {
            held.0 = None;
        }
        return;
    };
    if view.clip_playing {
        let now = view.clip_time + time.delta_secs();
        view.clip_time = if length > 0.0 { now % length } else { 0.0 };
    }
    let clip = view.clip.is_some().then_some(view.clip_time);
    if held.0 != clip {
        held.0 = clip;
    }
}

/// Each posed body moved to its motion's frame at the clock's time, on its
/// node entities, without building the scene again.
fn play_motion(
    view: Res<ModelView>,
    models: Query<&SceneModel>,
    mut transforms: Query<&mut Transform>,
) {
    if view.motion.is_empty() || view.hold.is_none() {
        return;
    }
    let step = kjk_game::held_pose::FRAME_MS as f32 / 1000.0;
    for (index, frames) in &view.motion {
        if frames.is_empty() {
            continue;
        }
        let frame = &frames[(view.clip_time / step) as usize % frames.len()];
        let Some(model) = models.iter().find(|model| model.index == *index) else {
            continue;
        };
        for (&node, &(place, turn)) in model.nodes.iter().zip(frame) {
            if let Ok(mut transform) = transforms.get_mut(node) {
                transform.translation = place;
                transform.rotation = turn;
            }
        }
    }
}

/// While a clip plays, each body's bones are read from where the clip has
/// put its nodes, so the Bones follow the clip.
fn follow_bones(
    mut view: ResMut<ModelView>,
    models: Query<&SceneModel>,
    globals: Query<&GlobalTransform>,
) {
    let playing = (view.clip.is_some() && view.hold.is_none())
        || (view.hold.is_some() && !view.motion.is_empty());
    let to_game = game_to_bevy().inverse();
    for bones in &mut view.bones {
        bones.live = None;
        if !playing {
            continue;
        }
        let Some(model) = models.iter().find(|model| model.index == bones.index) else {
            continue;
        };
        bones.live = Some(
            (model.nodes.iter())
                .map(|&node| {
                    globals
                        .get(node)
                        .map_or(Vec3::ZERO, |global| to_game * global.translation())
                })
                .collect(),
        );
    }
}

/// While the mesh is edited: a click selects what `picked_at` finds under
/// the pointer, a triangle's three corners or one vertex (Shift adds them,
/// or takes them away), and a drag with the left button
/// selects every vertex inside the box it draws (Shift adds them). A click
/// on no vertex lets go of the selection. Alt with the left button turns
/// the camera instead. The keys: A selects all, Alt+A none, L the linked
/// pieces, I inverts, and Delete or X deletes the faces selected. The
/// selection and the box are drawn by `selection_drawn`.
fn edit_clicks(
    mut view: ResMut<ModelView>,
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
) {
    let view = &mut *view;
    if !view.editing {
        view.box_from = None;
        return;
    }
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    if !view.keys_on_panel {
        let words: Option<&[&str]> = if keys.just_pressed(KeyCode::KeyA) {
            Some(if alt {
                &["select", "none"]
            } else {
                &["select", "all"]
            })
        } else if keys.just_pressed(KeyCode::KeyL) {
            Some(&["select", "linked"])
        } else if keys.just_pressed(KeyCode::KeyI) {
            Some(&["select", "invert"])
        } else if keys.any_just_pressed([KeyCode::Delete, KeyCode::KeyX]) {
            Some(&["delete"])
        } else {
            None
        };
        if let Some(words) = words {
            match view.mesh_command(words) {
                Ok(Some(said)) => view.message = Some(said),
                Ok(None) => {}
                Err(why) => view.message = Some(why),
            }
        }
    }
    let cursor = windows.single().ok().and_then(Window::cursor_position);
    if buttons.just_pressed(MouseButton::Left) {
        view.box_from = cursor.filter(|_| !view.pointer_on_panel && !view.gizmo_busy && !alt);
    }
    // A press that grabbed the gizmo is a drag of the selection, not a box.
    if view.gizmo_busy || view.mesh_drag.is_some() {
        view.box_from = None;
    }
    if !buttons.just_released(MouseButton::Left) {
        return;
    }
    let (Some(from), Some(to)) = (view.box_from.take(), cursor) else {
        return;
    };
    if from.distance(to) <= CLICK_MOST {
        let picked = view.picked_at(to);
        view.click_select(picked, shift);
    } else {
        if !shift {
            view.selection.clear();
        }
        let found = view.vertices_in_box(from, to);
        view.selection.extend(found);
    }
    view.message = Some(format!("{} vertices are selected.", view.selection.len()));
}

/// The move, turn and scale of `fit` about `middle`, in the scene's space.
fn fit_about(fit: &JointFit, middle: Vec3) -> Mat4 {
    Mat4::from_translation(middle + Vec3::from_array(fit.offset))
        * Mat4::from_quat(Quat::from_array(fit.turn).normalize())
        * Mat4::from_scale(Vec3::splat(fit.scale.max(0.001)))
        * Mat4::from_translation(-middle)
}

/// The vertices selected for editing, as dots over the model, and the box a
/// drag draws. At most `DOTS_MOST` dots are drawn.
fn selection_drawn(
    ctx: &egui::Context,
    view: &ModelView,
    cameras: &Query<(&Camera, &GlobalTransform), With<FlyCamera>>,
    view_rect: egui::Rect,
) {
    if !view.editing {
        return;
    }
    let Ok((camera, eye)) = cameras.single() else {
        return;
    };
    let painter = ctx
        .layer_painter(egui::LayerId::new(
            egui::Order::Background,
            egui::Id::new("selection"),
        ))
        .with_clip_rect(view_rect);
    let corner = viewport_corner(camera);
    let points = view.scene_vertices();
    let color = egui::Color32::from_rgb(255, 160, 40);
    // While the gizmo is dragged, the dots show where the selection goes.
    let change = match (&view.mesh_drag, view.selection_middle()) {
        (Some(fit), Some(middle)) => fit_about(fit, middle),
        _ => Mat4::IDENTITY,
    };
    for &(mesh, vertex) in view.selection.iter().take(DOTS_MOST) {
        let Some(point) = points.get(mesh).and_then(|mesh| mesh.get(vertex as usize)) else {
            continue;
        };
        let point = change.transform_point3(*point);
        if let Ok(spot) = camera.world_to_viewport(eye, game_to_bevy() * point) {
            let spot = spot + corner;
            painter.circle_filled(egui::pos2(spot.x, spot.y), 2.5, color);
        }
    }
    if let (Some(from), Some(now)) = (view.box_from, ctx.input(|input| input.pointer.latest_pos()))
    {
        let from = egui::pos2(from.x, from.y);
        if from.distance(now) > CLICK_MOST {
            painter.rect_stroke(
                egui::Rect::from_two_pos(from, now),
                0.0,
                egui::Stroke::new(1.0, color),
                egui::StrokeKind::Middle,
            );
        }
    }
}

/// The lines of the wireframe.
#[derive(Component)]
struct WireLine;

/// The first model's triangles drawn as lines over it, while the wireframe
/// is on and the model stands at rest: each edge once, lifted 0.6 mm off
/// the surface along the vertices' normals so it shows over it.
fn wire_lines(
    mut view: ResMut<ModelView>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    old: Query<Entity, With<WireLine>>,
) {
    if !std::mem::take(&mut view.wire_stale) {
        return;
    }
    for line in &old {
        commands.entity(line).despawn();
    }
    let rest = view.hold.is_none() && view.clip.is_none() && view.held.is_none();
    if !view.show_wireframe || !rest {
        return;
    }
    let Some(placed) = view
        .parts
        .first()
        .and_then(|part| part.scene.models.first())
    else {
        return;
    };
    let place = view.part_frame(0) * kjk_game::scene::placement(placed);
    let mut points: Vec<[f32; 3]> = Vec::new();
    for mesh in &placed.ir.meshes {
        let world = place
            * placed
                .ir
                .nodes
                .get(mesh.node)
                .map_or(Mat4::IDENTITY, |node| to_mat4(&node.world));
        let at = |vertex: u32| {
            let point = Vec3::from_array(mesh.positions[vertex as usize]);
            let normal = mesh
                .normals
                .get(vertex as usize)
                .map_or(Vec3::ZERO, |normal| Vec3::from_array(*normal));
            world.transform_point3(point)
                + world.transform_vector3(normal).normalize_or_zero() * 0.0006
        };
        let mut seen: std::collections::HashSet<(u32, u32)> = std::collections::HashSet::new();
        for corners in mesh.indices.as_chunks::<3>().0 {
            for (a, b) in [
                (corners[0], corners[1]),
                (corners[1], corners[2]),
                (corners[2], corners[0]),
            ] {
                if (a as usize) >= mesh.positions.len() || (b as usize) >= mesh.positions.len() {
                    continue;
                }
                if seen.insert((a.min(b), a.max(b))) {
                    points.push(at(a).to_array());
                    points.push(at(b).to_array());
                }
            }
        }
    }
    if points.is_empty() {
        return;
    }
    let mesh = Mesh::new(PrimitiveTopology::LineList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points);
    commands.spawn((
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb_u8(120, 170, 210),
            unlit: true,
            ..default()
        })),
        Transform::from_rotation(game_to_bevy()),
        Name::new("model view wireframe"),
        WireLine,
    ));
}

/// While the bones are shown: a click (the left button pressed and let go
/// within `CLICK_MOST` pixels) within `JOINT_NEAR` pixels of a joint of
/// the first model's bones picks that joint for the gizmo, and a click
/// elsewhere lets go of it. Not while a pick on the model is waited for,
/// nor while a body is posed.
fn joint_clicks(
    mut view: ResMut<ModelView>,
    buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<FlyCamera>>,
) {
    let view = &mut *view;
    if !view.show_bones || view.picking.is_some() || !view.posed.is_empty() || view.editing {
        view.joint_pressed = None;
        return;
    }
    let cursor = windows.single().ok().and_then(Window::cursor_position);
    if buttons.just_pressed(MouseButton::Left) {
        view.joint_pressed = cursor.filter(|_| !view.pointer_on_panel && !view.gizmo_busy);
    }
    if !buttons.just_released(MouseButton::Left) {
        return;
    }
    let (Some(pressed), Some(cursor)) = (view.joint_pressed.take(), cursor) else {
        return;
    };
    let (Ok((camera, eye)), Some(bones)) = (cameras.single(), view.first_bones()) else {
        return;
    };
    if pressed.distance(cursor) > CLICK_MOST {
        return;
    }
    let corner = viewport_corner(camera);
    let fits = view.shown_fits();
    let nearest = (bones.joints(&fits).into_iter())
        .filter_map(|joint| {
            let spot = camera
                .world_to_viewport(eye, game_to_bevy() * joint.at)
                .ok()?
                + corner;
            Some((spot.distance(cursor), joint.name))
        })
        .filter(|(distance, _)| *distance <= JOINT_NEAR)
        .min_by(|a, b| a.0.total_cmp(&b.0));
    match nearest {
        Some((_, name)) => {
            view.message = Some(format!(
                "Joint {name} is picked. Turn, move or scale it with the gizmo (E, W, R)."
            ));
            view.joint = Some(name);
        }
        None => view.joint = None,
    }
    view.joint_drag = None;
}

/// Where the camera's viewport begins in the window, in logical pixels:
/// a point of the viewport is that far from a point of the window.
fn viewport_corner(camera: &Camera) -> Vec2 {
    camera
        .logical_viewport_rect()
        .map_or(Vec2::ZERO, |area| area.min)
}

/// The camera's view centered on the part of the window the panel leaves
/// free, so the models are framed in the middle of what is seen and not
/// under the panel. The camera still draws the whole window, as egui draws
/// the panel through it. Its picture is a part of a larger one, whose
/// middle is the free part's middle (`SubCameraView`).
fn fit_viewport(
    view: Res<ModelView>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut cameras: Query<&mut Camera, With<FlyCamera>>,
) {
    let (Some(free), Ok(window)) = (view.free, windows.single()) else {
        return;
    };
    let whole = UVec2::new(window.physical_width(), window.physical_height()).max(UVec2::ONE);
    let middle = ((free.min + free.max).as_vec2() / 2.0).min(whole.as_vec2());
    // The larger picture reaches as far past the middle on each side as the
    // window does on its farther side.
    let half = middle.max(whole.as_vec2() - middle);
    let full = (half * 2.0).ceil().as_uvec2().max(UVec2::ONE);
    let sub = bevy::camera::SubCameraView {
        full_size: full,
        offset: full.as_vec2() / 2.0 - middle,
        size: whole,
    };
    for mut camera in &mut cameras {
        if camera.sub_camera_view != Some(sub) {
            camera.sub_camera_view = Some(sub);
        }
    }
}

fn place_camera(view: Res<ModelView>, mut cameras: Query<&mut Transform, With<FlyCamera>>) {
    let transform = view.orbit.transform();
    for mut camera in &mut cameras {
        *camera = transform;
    }
}

/// The viewer's commands from `--cmds`; a refused one is said in the panel.
fn commands(
    mut view: ResMut<ModelView>,
    mut requests: ResMut<console::EditRequests>,
    mut exit: MessageWriter<AppExit>,
) {
    for words in std::mem::take(&mut requests.0) {
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        if let Err(why) = command(&mut view, &mut exit, &words) {
            view.message = Some(why);
        }
    }
}

/// One of the viewer's commands. `frame` frames the models again, and
/// `target X Y Z` turns the camera around that point (game space, meters).
/// `orbit YAW PITCH [DISTANCE]` places the camera: its turn around the
/// models from the +X axis and its height angle in degrees, and its
/// distance in meters. `compare GAME MODEL [LEVEL]` shows a second model,
/// `uncompare` takes it away, and `layout side` or `layout overlay` stands
/// it beside the first or over it. `picker` starts the picker again and
/// closes the viewer, and `close` closes it. `hold` puts the model in a
/// character's hand (`ModelView::hold_command`), and `pick` sets the origin
/// or a hook at a point of the model (`ModelView::pick_command`). The Transform tab's
/// commands are `ModelView::adjust_command`'s.
fn command(
    view: &mut ModelView,
    exit: &mut MessageWriter<AppExit>,
    words: &[&str],
) -> Result<Option<String>, String> {
    let number = |word: &str| {
        (word.parse::<f32>().ok())
            .filter(|value| value.is_finite())
            .ok_or(format!("{word} is not a number"))
    };
    match words {
        ["frame"] => view.orbit = view.framing(),
        ["target", x, y, z] => {
            view.orbit.target = Vec3::new(number(x)?, number(y)?, number(z)?);
        }
        ["compare", key, name, rest @ ..] => view.compare(key, name, rest.first().copied())?,
        ["uncompare"] => view.stop_comparing(),
        ["uncompare", name] => view.uncompare(name)?,
        ["layout", "side"] => view.set_layout(Layout::SideBySide),
        ["layout", "overlay"] => view.set_layout(Layout::Overlay),
        ["orbit", yaw, pitch, rest @ ..] if rest.len() <= 1 => {
            let (yaw, pitch) = (number(yaw)?, number(pitch)?);
            let distance = rest.first().map(|word| number(word)).transpose()?;
            let orbit = &mut view.orbit;
            orbit.yaw = yaw.to_radians();
            orbit.pitch = pitch.to_radians().clamp(-STEEPEST, STEEPEST);
            if let Some(distance) = distance {
                orbit.distance = distance.clamp(NEAREST, FURTHEST);
            }
        }
        ["hold", rest @ ..] => view.hold_command(rest)?,
        ["bones", rest @ ..] => view.bones_command(rest)?,
        ["wireframe", "on"] => {
            view.show_wireframe = true;
            view.wire_stale = true;
        }
        ["wireframe", "off"] => {
            view.show_wireframe = false;
            view.wire_stale = true;
        }
        ["mesh", rest @ ..] => return view.mesh_command(rest),
        ["clip", rest @ ..] => view.clip_command(rest)?,
        ["hang", rest @ ..] => view.hang_command(rest)?,
        ["unhang", model] => view.hang_command(&[model])?,
        ["rig", rest @ ..] => view.rig_command(rest)?,
        ["joint", rest @ ..] => return view.joint_command(rest),
        ["pick", rest @ ..] => return view.pick_command(rest),
        ["blender", rest @ ..] => return view.blender_command(rest),
        ["picker"] => view.to_picker = true,
        ["save"] => return view.save_project(None).map(Some),
        ["active", model] => {
            let at = view.find_part(model)?;
            view.make_active(at)?;
        }
        ["tab", name] => {
            view.tab = (Tab::ALL.into_iter())
                .find(|tab| tab.word() == *name)
                .ok_or(format!(
                    "tab: {name} is not model, transform, mesh, rig or export"
                ))?;
        }
        ["open", "project", name] => view.open_project(name)?,
        ["save", name] => return view.save_project(Some(name)).map(Some),
        ["close"] => {
            exit.write(AppExit::Success);
        }
        _ => {
            if let Some(done) = view.adjust_command(words) {
                done?;
                return Ok(None);
            }
            return Err(format!(
                "edit {}: not a model viewer command",
                words.join(" ")
            ));
        }
    }
    Ok(None)
}

/// The viewer's top bar: Back to picker, the first model's name, the Agent
/// link box and Close.
fn viewer_bar(root: &mut egui::Ui, view: &mut ModelView, quit: &mut bool, asked: &mut Vec<String>) {
    egui::Panel::top("bar")
        .exact_size(theme::BAR)
        .frame(theme::bar_frame())
        .show(root, |ui| {
            ui.horizontal_centered(|ui| {
                if ui
                    .button("← Back to picker")
                    .on_hover_text("Close the viewer and open the picker.")
                    .clicked()
                {
                    if view.has_changes() {
                        view.leaving = Some(Leaving::ToPicker);
                    } else {
                        view.to_picker = true;
                    }
                }
                ui.add_space(12.0);
                // A model from a file: its project's name, typed here, and
                // Create project or Save. A name other than the project's
                // saves a copy under it.
                let file = (view.parts.first())
                    .filter(|part| matches!(part.from, From::File { .. }))
                    .map(|part| {
                        (
                            part.short().to_string(),
                            part.name.clone(),
                            part.project.as_ref().map(|project| project.name.clone()),
                        )
                    });
                match file {
                    Some((short, path, project)) => {
                        let wanted = project
                            .clone()
                            .unwrap_or_else(|| suggested_project_name(&short));
                        if view.name_for.as_deref() != Some(wanted.as_str())
                            && (project.is_some() || view.project_typed.trim().is_empty())
                        {
                            view.project_typed = wanted.clone();
                            view.name_for = Some(wanted);
                        }
                        ui.add(
                            egui::TextEdit::singleline(&mut view.project_typed)
                                .hint_text("Project name")
                                .desired_width(320.0),
                        )
                        .on_hover_text(format!(
                            "The name of the model project this model is kept as. From {path}."
                        ));
                        let typed = view.project_typed.trim().to_string();
                        let same = project.as_deref() == Some(typed.as_str());
                        let problem = model_edit::project::name_problem(&typed);
                        let taken = !same && project_taken(&typed);
                        let (label, tip) = match (&project, same) {
                            (None, _) => (
                                "Create project",
                                "Keep this model and its adjustment as a model project of this \
                                 name.",
                            ),
                            (Some(_), true) => ("Save", "Save the changes into this project."),
                            (Some(_), false) => (
                                "Save as new",
                                "Keep this model, with its changes, as a new project of this name. \
                                 The project it came from stays as it was last saved.",
                            ),
                        };
                        let button = ui
                            .add_enabled(problem.is_none() && !taken, theme::primary_button(label))
                            .on_hover_text(tip);
                        let button = match (&problem, taken) {
                            (Some(problem), _) => button.on_disabled_hover_text(format!(
                                "This name cannot be used: {problem}."
                            )),
                            (None, true) => button.on_disabled_hover_text(
                                "A model project of this name exists already.",
                            ),
                            (None, false) => button,
                        };
                        if button.clicked() {
                            let result = view.save_project(Some(&typed));
                            view.message = Some(result.unwrap_or_else(|why| why));
                        }
                        let state = match (&project, view.has_changes()) {
                            (None, _) => "File, not kept yet",
                            (Some(_), true) => "Unsaved changes",
                            (Some(_), false) => "Saved",
                        };
                        ui.label(egui::RichText::new(state).color(theme::TEXT_DIM));
                    }
                    None => {
                        if let Some(part) = view.parts.first() {
                            ui.label(egui::RichText::new(part.shown()).strong())
                                .on_hover_text(&part.name);
                            ui.label(
                                egui::RichText::new(part.origin_label()).color(theme::TEXT_DIM),
                            );
                        }
                    }
                }
                // The mode: the model as a whole, or its mesh's vertices.
                ui.add_space(12.0);
                ui.separator();
                let editable =
                    (view.parts.first()).is_some_and(|part| matches!(part.from, From::File { .. }));
                for (on, label, tip) in [
                    (
                        false,
                        "Object",
                        "Work on the model as a whole: its scale, turn, origin and hooks.",
                    ),
                    (
                        true,
                        "Edit mesh",
                        "Select the model's vertices and move, turn, scale or delete them.",
                    ),
                ] {
                    let button = ui
                        .add_enabled(
                            editable || !on,
                            egui::Button::new(label).selected(view.editing == on),
                        )
                        .on_hover_text(tip)
                        .on_disabled_hover_text("Only a model from a file can be edited.");
                    if button.clicked() && view.editing != on {
                        asked.push(format!("mesh edit {}", if on { "on" } else { "off" }));
                        if on {
                            view.tab = Tab::Mesh;
                        }
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .button("Quit")
                        .on_hover_text("Close the model viewer (Ctrl+Q).")
                        .clicked()
                    {
                        *quit = true;
                    }
                    let mut on = view.link.is_some();
                    if ui
                        .checkbox(&mut on, "Agent link")
                        .on_hover_text(
                            "Let an agent on this computer read the viewer and send it commands.",
                        )
                        .changed()
                    {
                        view.link = if on {
                            match crate::agent::WindowLink::open(view.headless) {
                                Ok(link) => Some(link),
                                Err(why) => {
                                    view.message =
                                        Some(format!("Failed to start agent link: {why}"));
                                    None
                                }
                            }
                        } else {
                            None
                        };
                    }
                    ui.separator();
                    if !view.bones.is_empty()
                        && ui
                            .add(egui::Button::new("Bones").selected(view.show_bones))
                            .on_hover_text(
                                "Draw the bones of each body shown: a dot at each joint and a \
                                 line to the joint it hangs from. The first model's bones are \
                                 yellow, and a compared model's bones are cyan.",
                            )
                            .clicked()
                    {
                        asked.push(format!(
                            "bones {}",
                            if view.show_bones { "off" } else { "on" }
                        ));
                    }
                    if editable
                        && ui
                            .add(egui::Button::new("Wireframe").selected(view.show_wireframe))
                            .on_hover_text("Draw the first model's triangles as lines over it.")
                            .clicked()
                    {
                        let word = if view.show_wireframe { "off" } else { "on" };
                        asked.push(format!("wireframe {word}"));
                    }
                });
            });
        });
}

/// The agent link's turn: the inbox's commands run, and `live.json`
/// written with what the viewer shows.
fn link(mut view: ResMut<ModelView>, mut exit: MessageWriter<AppExit>) {
    let Some(mut link) = view.link.take() else {
        return;
    };
    link.tick(
        &mut *view,
        |view, words, _| command(view, &mut exit, words),
        |view| {
            let mut live = facts(view);
            if let Some(fields) = live.as_object_mut() {
                fields.insert("window".into(), "model_viewer".into());
            }
            live
        },
    );
    view.link = Some(link);
}

/// The picture of the window that the link's `shot` asked for.
fn take_shot(mut view: ResMut<ModelView>, mut commands: Commands) {
    if let Some(path) = view
        .link
        .as_mut()
        .and_then(crate::agent::WindowLink::take_shot)
    {
        crate::agent::screenshot(&mut commands, path);
    }
}

/// Back to the picker, when asked: this program started again with no
/// model, and the viewer closed. The agent link stays on in the picker when
/// it is on here. A run without a window only says what it would start.
fn back_to_picker(mut view: ResMut<ModelView>, mut exit: MessageWriter<AppExit>) {
    if !std::mem::take(&mut view.to_picker) {
        return;
    }
    if view.headless {
        info!(target: "editor", "would start kjk-level-editor");
        view.message = Some("would start kjk-level-editor".to_string());
        return;
    }
    let started = std::env::current_exe().and_then(|me| {
        let mut start = std::process::Command::new(me);
        match crate::agent::carried(view.link.is_some()) {
            Some(name) => start.env(crate::agent::VAR, name),
            None => start.env_remove(crate::agent::VAR),
        };
        start.spawn()
    });
    match started {
        Ok(_) => {
            exit.write(AppExit::Success);
        }
        Err(why) => view.message = Some(format!("Failed to launch picker: {why}")),
    }
}

fn game_label(game: Game) -> &'static str {
    match game {
        Game::Kotor1 => "KOTOR 1",
        Game::Kotor2 => "KOTOR 2",
        Game::JediAcademy => "Jedi Academy",
    }
}

/// A part's size or count beside the first model's, as the second over the
/// first ("×0.37"); `None` when the first is nothing.
fn ratio(second: f32, first: f32) -> Option<String> {
    (first > 0.0).then(|| format!("×{:.2}", second / first))
}

fn window(
    mut contexts: EguiContexts,
    mut view: ResMut<ModelView>,
    cameras: Query<(&Camera, &GlobalTransform), With<FlyCamera>>,
    mut exit: MessageWriter<AppExit>,
) {
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let ctx = ctx.clone();
    let view = &mut *view;
    if !view.fonts_set {
        view.fonts_set = true;
        crate::theme::apply(&ctx);
        if let Ok(fonts) = ::fonts::system() {
            crate::ui::use_fonts(&ctx, fonts);
        }
    }
    let mut root = egui::Ui::new(
        ctx.clone(),
        "model view".into(),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );
    // A model to compare with, picked this frame: where from (a game's key
    // or `FILE_KEY`), and its name or path.
    let mut picked: Option<(&'static str, String)> = None;
    let mut remove = false;
    let mut remove_one: Option<usize> = None;
    let mut layout = view.layout;
    // The panel's commands asked for this frame (`adjust_command`).
    let mut asked: Vec<String> = Vec::new();
    let mut quit = ctx.input(|input| input.modifiers.command && input.key_pressed(egui::Key::Q));
    viewer_bar(&mut root, view, &mut quit, &mut asked);
    egui::Panel::right("model")
        .resizable(true)
        .default_size(380.0)
        .frame(egui::Frame::new().fill(theme::PANEL))
        .show(&mut root, |ui| {
            egui::Panel::top("outliner")
                .resizable(true)
                .default_size(230.0)
                .frame(egui::Frame::new().fill(theme::PANEL).inner_margin(10))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Outliner").strong().color(theme::TEXT));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let full = view.parts.len() >= MOST_MODELS;
                            if ui
                                .add_enabled(!full, egui::Button::new("Add a model…"))
                                .on_hover_text(format!(
                                    "Show another model with these: a game's model, an FBX file \
                                     or a model project. {} of at most {MOST_MODELS} models are \
                                     shown.",
                                    view.parts.len()
                                ))
                                .clicked()
                            {
                                view.adding = !view.adding;
                            }
                        });
                    });
                    egui::ScrollArea::vertical()
                        .id_salt("outliner")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            outliner_rows(ui, view, &mut remove_one, &mut asked);
                            if view.parts.len() > 1 {
                                ui.horizontal(|ui| {
                                    ui.radio_value(&mut layout, Layout::SideBySide, "Side by side");
                                    ui.radio_value(&mut layout, Layout::Overlay, "Overlay");
                                    if ui
                                        .button("Remove all")
                                        .on_hover_text("Stop showing every model but the first.")
                                        .clicked()
                                    {
                                        remove = true;
                                    }
                                });
                            }
                        });
                });
            if let Some(message) = view.message.clone() {
                egui::Panel::bottom("message")
                    .frame(egui::Frame::new().fill(theme::PANEL).inner_margin(10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui
                                .small_button("×")
                                .on_hover_text("Hide this message.")
                                .clicked()
                            {
                                view.message = None;
                            }
                            ui.colored_label(ui.visuals().warn_fg_color, message);
                        });
                    });
            }
            egui::Frame::new().inner_margin(10).show(ui, |ui| {
                properties(ui, view, &mut asked);
            });
        });
    // The window that adds a model, from Add a model… in the Outliner.
    let mut adding = view.adding;
    egui::Window::new("Add a model")
        .open(&mut adding)
        .collapsible(false)
        .resizable(false)
        .default_width(420.0)
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-400.0, 60.0))
        .show(&ctx, |ui| {
            ui.horizontal(|ui| {
                for game in [Game::Kotor1, Game::Kotor2, Game::JediAcademy] {
                    ui.selectable_value(
                        &mut view.compare_from,
                        CompareFrom::Game(game),
                        game_label(game),
                    );
                }
                ui.selectable_value(&mut view.compare_from, CompareFrom::File, "File");
                ui.selectable_value(&mut view.compare_from, CompareFrom::Project, "Project");
            });
            let key = match view.compare_from {
                CompareFrom::Game(game) => game.key(),
                CompareFrom::File => FILE_KEY,
                CompareFrom::Project => PROJECT_KEY,
            };
            ui.horizontal(|ui| {
                let hint = match view.compare_from {
                    CompareFrom::Game(_) => "Model name",
                    CompareFrom::File => "Path of an FBX file",
                    CompareFrom::Project => "Model project name",
                };
                ui.add(
                    egui::TextEdit::singleline(&mut view.compare_name)
                        .hint_text(hint)
                        .desired_width(220.0),
                );
                if view.compare_from == CompareFrom::File
                    && ui
                        .button("Browse")
                        .on_hover_text("Choose an FBX file.")
                        .clicked()
                    && let Some(path) = choose_fbx()
                {
                    picked = Some((key, path));
                }
                let ready = !view.compare_name.trim().is_empty();
                if ui
                    .add_enabled(ready, egui::Button::new("Add"))
                    .on_hover_text("Show this model with the models shown.")
                    .clicked()
                {
                    picked = Some((key, view.compare_name.trim().to_string()));
                }
            });
            // The installed models whose names hold what was typed.
            let typed = view.compare_name.trim().to_ascii_lowercase();
            // The model projects whose names hold what was typed, or
            // the latest while nothing is typed.
            if view.compare_from == CompareFrom::Project {
                let projects = model_edit::project::root(|var| std::env::var(var).ok())
                    .map_or_else(Vec::new, |root| model_edit::project::list(&root));
                let shown: Vec<&ModelProject> = (projects.iter())
                    .filter(|project| project.name.contains(&typed))
                    .take(SUGGESTIONS)
                    .collect();
                if shown.is_empty() {
                    ui.label(egui::RichText::new("No model project matches.").weak());
                }
                if !shown.iter().any(|project| project.name == typed) {
                    ui.horizontal_wrapped(|ui| {
                        for project in shown {
                            let button = ui.small_button(&project.name);
                            if button.clicked() {
                                picked = Some((key, project.name.clone()));
                            }
                            button.context_menu(|ui| {
                                if ui.button("Add").clicked() {
                                    picked = Some((key, project.name.clone()));
                                    ui.close();
                                }
                                if ui.button("Open").clicked() {
                                    asked.push(format!("open project {}", project.name));
                                    ui.close();
                                }
                                if ui.button("Delete…").clicked() {
                                    view.deleting =
                                        Some((project.name.clone(), project.folder.clone()));
                                    ui.close();
                                }
                            });
                        }
                    });
                }
            }
            if let CompareFrom::Game(game) = view.compare_from
                && !typed.is_empty()
            {
                let matches = view.catalog.matching(game, &typed, SUGGESTIONS);
                let exact = matches.iter().any(|model| model.name == typed);
                if !exact {
                    for model in matches {
                        let label = format!("{}   {}", model.name, model.kind.single());
                        if ui.small_button(label).clicked() {
                            picked = Some((key, model.name.clone()));
                        }
                    }
                }
            }
        });
    view.adding = adding && picked.is_none();
    // The timeline under the view: the pose, the clip, and its time.
    egui::Panel::bottom("timeline")
        .exact_size(theme::BAR)
        .frame(theme::bar_frame())
        .show(&mut root, |ui| {
            ui.horizontal_centered(|ui| hold_section(ui, view, &mut asked));
        });
    // The tools along the view's left edge.
    egui::Panel::left("tools")
        .exact_size(84.0)
        .resizable(false)
        .frame(egui::Frame::new().fill(theme::PANEL).inner_margin(6))
        .show(&mut root, |ui| tool_strip(ui, view, &mut asked));
    let free = root.available_rect_before_wrap();
    let pixels = ctx.pixels_per_point();
    let (low, high) = (free.min, free.max);
    view.free = Some(URect::new(
        (low.x * pixels).round().max(0.0) as u32,
        (low.y * pixels).round().max(0.0) as u32,
        (high.x * pixels).round().max(0.0) as u32,
        (high.y * pixels).round().max(0.0) as u32,
    ));
    view_hints(&ctx, view, free);
    hook_labels(&ctx, view, &cameras, free);
    bone_lines(&ctx, view, &cameras, free);
    selection_drawn(&ctx, view, &cameras, free);
    // The pointer is on the panel, or on a bar, wherever it is outside the
    // part of the window the 3D view shows: a scroll there scrolls the
    // panel, and does not zoom the camera.
    let in_view = ctx
        .input(|input| input.pointer.latest_pos())
        .is_some_and(|at| free.contains(at));
    view.pointer_on_panel =
        !in_view || ctx.egui_wants_pointer_input() || ctx.is_pointer_over_egui();
    view.keys_on_panel = ctx.egui_wants_keyboard_input();
    gizmo_in_view(&ctx, view, &cameras, free);
    if let Some((key, name)) = picked {
        view.compare_name = name.clone();
        // A model that does not read is said in the panel (`compare`).
        let _ = view.compare(key, &name, None);
    }
    if remove {
        view.stop_comparing();
    } else if let Some(at) = remove_one
        && let Err(why) = view.remove_part(at)
    {
        view.message = Some(why);
    }
    view.set_layout(layout);
    for line in asked {
        let words: Vec<&str> = line.split_whitespace().collect();
        let done = match words.as_slice() {
            ["hold", rest @ ..] => Some(view.hold_command(rest)),
            ["bones", rest @ ..] => Some(view.bones_command(rest)),
            ["wireframe", on] => {
                view.show_wireframe = *on == "on";
                view.wire_stale = true;
                Some(Ok(()))
            }
            ["mesh", rest @ ..] => Some(view.mesh_command(rest).map(|said| {
                if let Some(said) = said {
                    view.message = Some(said);
                }
            })),
            ["clip", rest @ ..] => Some(view.clip_command(rest)),
            ["hang", rest @ ..] => Some(view.hang_command(rest)),
            ["unhang", model] => Some(view.hang_command(&[model])),
            ["rig", rest @ ..] => Some(view.rig_command(rest)),
            ["open", "project", name] => Some(view.open_project(name)),
            ["active", model] => Some(view.find_part(model).and_then(|at| view.make_active(at))),
            ["joint", rest @ ..] => Some(view.joint_command(rest).map(|said| {
                if let Some(said) = said {
                    view.message = Some(said);
                }
            })),
            ["pick", rest @ ..] => Some(view.pick_command(rest).map(|_| ())),
            ["blender", rest @ ..] => Some(view.blender_command(rest).map(|_| ())),
            _ => view.adjust_command(&words),
        };
        // A command that fails stops the ones asked after it, which may
        // need it (Create project and rig), and its reason stays shown.
        if let Some(Err(why)) = done {
            view.message = Some(why);
            break;
        }
    }
    if quit && view.has_changes() {
        view.leaving = Some(Leaving::Quit);
        quit = false;
    }
    if unsaved_dialog(&ctx, view) {
        quit = true;
    }
    delete_dialog(&ctx, view);
    if quit {
        exit.write(AppExit::Success);
    }
}

/// The question before a model project is deleted: its name and folder,
/// and that this cannot be undone.
fn delete_dialog(ctx: &egui::Context, view: &mut ModelView) {
    let Some((name, folder)) = view.deleting.clone() else {
        return;
    };
    let mut answer = None;
    egui::Modal::new(egui::Id::new("delete model project")).show(ctx, |ui| {
        ui.set_width(420.0);
        ui.heading(format!("Delete {name}?"));
        ui.label(format!(
            "The project's folder {} and everything in it are removed. This cannot be undone.",
            folder.display()
        ));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.add(theme::primary_button("Delete")).clicked() {
                answer = Some(true);
            }
            if ui.button("Cancel").clicked() {
                answer = Some(false);
            }
        });
    });
    match answer {
        Some(true) => {
            view.deleting = None;
            let said = view.delete_project(&name, &folder);
            view.message = Some(said.unwrap_or_else(|why| why));
        }
        Some(false) => view.deleting = None,
        None => {}
    }
}

/// The question when the viewer is left with changes not saved: Save,
/// Don't save, or Cancel. True when the viewer is to quit now.
fn unsaved_dialog(ctx: &egui::Context, view: &mut ModelView) -> bool {
    let Some(leaving) = view.leaving else {
        return false;
    };
    let name = (view.parts.first())
        .and_then(|part| part.project.as_ref())
        .map_or_else(String::new, |project| project.name.clone());
    let mut answer: Option<Option<bool>> = None;
    egui::Modal::new(egui::Id::new("unsaved changes")).show(ctx, |ui| {
        ui.set_width(400.0);
        ui.heading(format!("Save the changes to {name}?"));
        ui.label("The changes are lost if they are not saved.");
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.add(theme::primary_button("Save")).clicked() {
                answer = Some(Some(true));
            }
            if ui.button("Don't save").clicked() {
                answer = Some(Some(false));
            }
            if ui.button("Cancel").clicked() {
                answer = Some(None);
            }
        });
    });
    let Some(answer) = answer else {
        return false;
    };
    view.leaving = None;
    match answer {
        None => return false,
        Some(true) => {
            if let Err(why) = view.save_project(None) {
                view.message = Some(why);
                return false;
            }
        }
        Some(false) => view.unsaved = false,
    }
    match leaving {
        Leaving::ToPicker => {
            view.to_picker = true;
            false
        }
        Leaving::Quit => true,
    }
}

/// The window's close button: as Quit, asking first while changes are not
/// saved.
fn close_requests(
    mut requests: MessageReader<bevy::window::WindowCloseRequested>,
    mut view: ResMut<ModelView>,
    mut exit: MessageWriter<AppExit>,
) {
    if requests.read().count() == 0 {
        return;
    }
    if view.has_changes() {
        view.leaving = Some(Leaving::Quit);
    } else {
        exit.write(AppExit::Success);
    }
}

/// Node `node`'s place in its model's space, with each node in its
/// parent's space as `locals` says.
fn node_place(model: &asset_odyssey::model::ModelIr, locals: &[(Vec3, Quat)], node: usize) -> Mat4 {
    let mut place = Mat4::IDENTITY;
    let mut at = Some(node);
    while let Some(index) = at {
        let (translation, rotation) = locals[index];
        place = Mat4::from_rotation_translation(rotation, translation) * place;
        at = model.nodes[index].parent;
    }
    place
}

/// How far along `ray` (from a point, along a unit direction) it hits the
/// triangle `corners`, from either side, or `None` where it misses it or
/// the triangle is behind its start (Moller and Trumbore's test).
fn ray_hits((from, way): (Vec3, Vec3), [a, b, c]: [Vec3; 3]) -> Option<f32> {
    let (ab, ac) = (b - a, c - a);
    let across = way.cross(ac);
    let det = ab.dot(across);
    if det.abs() < 1e-12 {
        return None;
    }
    let to_start = from - a;
    let u = to_start.dot(across) / det;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let up = to_start.cross(ab);
    let v = way.dot(up) / det;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let distance = ac.dot(up) / det;
    (distance > 0.0).then_some(distance)
}

/// The unit vector of axis `word` (`x`, `y` or `z`, either case).
fn axis_of(word: &str) -> Result<Vec3, String> {
    match word.to_ascii_lowercase().as_str() {
        "x" => Ok(Vec3::X),
        "y" => Ok(Vec3::Y),
        "z" => Ok(Vec3::Z),
        _ => Err(format!("{word} is not x, y or z")),
    }
}

/// The word for a grip in the `hold` command and in `dump`.
fn grip_word(grip: Grip) -> &'static str {
    match grip {
        Grip::Rifle => "rifle",
        Grip::Pistol => "pistol",
    }
}

/// The word for a stance in the `hold` command and in `dump`.
/// K1's gun a posed body holds for `grip`.
fn gun_name(grip: Grip) -> &'static str {
    match grip {
        Grip::Rifle => POSE_RIFLE,
        Grip::Pistol => POSE_PISTOL,
    }
}

/// Whether `ir` is a body the viewer can pose: it has bones, a mesh bound
/// to them (`model_edit::export::is_body`), and a right hand node
/// (`rhand`) a gun hangs from.
fn is_posable(ir: &asset_odyssey::model::ModelIr) -> bool {
    model_edit::export::is_body(ir) && ir.node_index(asset_odyssey::hooks::HANDS[0]).is_some()
}

/// What a body's poser is kept by: where its model is from, its name, and
/// how many nodes and meshes it has, so a body read again from a changed
/// file gets a new poser.
fn body_key(part: &Part) -> String {
    let (nodes, meshes) = (part.scene.models.first()).map_or((0, 0), |placed| {
        (placed.ir.nodes.len(), placed.ir.meshes.len())
    });
    format!("{}:{}:{nodes}:{meshes}", part.key(), part.name)
}

/// A joint of a body shown (`Bones::joints`): its node's name, its place in
/// game space, and the joint it hangs from, if it hangs from one.
#[derive(Clone, Debug)]
struct Joint {
    name: String,
    at: Vec3,
    parent: Option<usize>,
}

/// The bones of a body shown: its model's name, whether it is the first
/// model, where the model stands in the scene (`place`), its nodes with
/// each one's place in the model's space as shown, and its joints: each a
/// node that is a bone, with the joint it hangs from (an index into
/// `joints`).
#[derive(Clone, Debug)]
struct Bones {
    model: String,
    first: bool,
    /// The model's index in the scene (`SceneModel::index`).
    index: usize,
    /// Each node's place in game space while a clip moves it
    /// (`follow_bones`), or none.
    live: Option<Vec<Vec3>>,
    place: Mat4,
    nodes: Vec<asset_odyssey::model::NodeIr>,
    worlds: Vec<Mat4>,
    joints: Vec<(usize, Option<usize>)>,
}

impl Bones {
    /// Each joint where it stands with `fits` (`model_edit::rig::
    /// fitted_worlds`), in game space.
    fn joints(&self, fits: &[JointFit]) -> Vec<Joint> {
        if let Some(live) = &self.live {
            return (self.joints.iter())
                .map(|&(node, parent)| Joint {
                    name: self.nodes[node].name.clone(),
                    at: live.get(node).copied().unwrap_or(Vec3::ZERO),
                    parent,
                })
                .collect();
        }
        let worlds = match fits.is_empty() {
            true => self.worlds.clone(),
            false => model_edit::rig::fitted_worlds(&self.nodes, &self.worlds, fits),
        };
        (self.joints.iter())
            .map(|&(node, parent)| Joint {
                name: self.nodes[node].name.clone(),
                at: self.place.transform_point3(worlds[node].w_axis.truncate()),
                parent,
            })
            .collect()
    }

    /// The node of the joint named `name`.
    fn node_of(&self, name: &str) -> Option<usize> {
        (self.joints.iter())
            .map(|&(node, _)| node)
            .find(|&node| self.nodes[node].name.eq_ignore_ascii_case(name))
    }
}

/// `fits` with `fit` in the place of the fit of the same joint, if there
/// is one. A fit that leaves its joint where it is is taken away.
fn replace_fit(fits: &mut Vec<JointFit>, fit: JointFit) {
    fits.retain(|known| !known.joint.eq_ignore_ascii_case(&fit.joint));
    if !fit.is_none() {
        fits.push(fit);
    }
}

/// The bones of each body in `scene`: each model that hangs from no other
/// and has a mesh bound to bones. A bone is a node a skin moves, or a node
/// above one, short of the model's own node. Each joint stands where the
/// model's nodes stand now, posed or at rest.
fn bones_of(scene: &LoadedScene) -> Vec<Bones> {
    let mut all = Vec::new();
    for (index, placed) in scene.models.iter().enumerate() {
        let ir = &placed.ir;
        // A model on a hand (a gun) has no bones to draw. A hung head
        // stands at its body's headhook (`attach`).
        if placed.hook.is_some() && placed.attach.is_none() {
            continue;
        }
        let mut bone = vec![false; ir.nodes.len()];
        for skin in ir.meshes.iter().filter_map(|mesh| mesh.skin.as_ref()) {
            for &joint in &skin.joints {
                let mut at = Some(joint);
                while let Some(node) = at {
                    let Some(this) = ir.nodes.get(node) else {
                        break;
                    };
                    if this.parent.is_none() || bone[node] {
                        break;
                    }
                    bone[node] = true;
                    at = this.parent;
                }
            }
        }
        if !bone.contains(&true) {
            continue;
        }
        // Each node's place in the model's space, from its place and turn
        // in its parent's. A node comes after its parent.
        let mut worlds: Vec<Mat4> = Vec::with_capacity(ir.nodes.len());
        for node in &ir.nodes {
            let local = Mat4::from_rotation_translation(
                Quat::from_array(node.rotation).normalize(),
                Vec3::from_array(node.translation),
            );
            let above = (node.parent)
                .and_then(|parent| worlds.get(parent).copied())
                .unwrap_or(Mat4::IDENTITY);
            worlds.push(above * local);
        }
        let mut numbers: Vec<Option<usize>> = vec![None; ir.nodes.len()];
        let mut joints = Vec::new();
        for (node, this) in ir.nodes.iter().enumerate() {
            if !bone[node] {
                continue;
            }
            numbers[node] = Some(joints.len());
            let parent = (this.parent).and_then(|parent| numbers.get(parent).copied().flatten());
            joints.push((node, parent));
        }
        all.push(Bones {
            model: ir.name.clone(),
            first: index == 0,
            index,
            live: None,
            place: match placed.hook {
                Some(_) => placed.attach.as_ref().map_or(Mat4::IDENTITY, to_mat4),
                None => kjk_game::scene::placement(placed),
            },
            nodes: ir.nodes.clone(),
            worlds,
            joints,
        });
    }
    all
}

fn stance_word(stance: Stance) -> &'static str {
    match stance {
        Stance::Ready => "ready",
        Stance::Aimed => "aimed",
        Stance::Shot => "firing",
        Stance::Walking => "walking",
        Stance::Running => "running",
    }
}

/// The FBX section: the first model written as FBX for Blender, with its
/// textures beside it, into the folder typed or the default one. Each
/// control asks for the command an agent would send, into `asked`.
fn fbx_section(ui: &mut egui::Ui, view: &mut ModelView, asked: &mut Vec<String>) {
    let default = view
        .fbx_folder()
        .map_or_else(|why| why, |folder| folder.display().to_string());
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut view.fbx_typed)
                .hint_text(theme::short_path(&default))
                .desired_width(220.0),
        )
        .on_hover_text(format!(
            "The folder the FBX file is written into. Default: {default}"
        ));
        if ui.button("Browse").clicked()
            && let Some(folder) = rfd::FileDialog::new()
                .set_title("Write FBX into folder")
                .pick_folder()
        {
            view.fbx_typed = folder.display().to_string();
        }
    });
    // A KOTOR body's clips, written as animations.
    let body_clips = (view.parts.first())
        .is_some_and(|part| matches!(part.from, From::Game(Game::Kotor1 | Game::Kotor2)))
        && !view.first_clips().is_empty();
    let mut clips = view.fbx_clips;
    if ui
        .add_enabled(
            body_clips,
            egui::Checkbox::new(&mut clips, "With the body's clips"),
        )
        .on_hover_text(format!(
            "Write the body's {} KOTOR clips into the FBX file as animations, so Blender can \
             start from the game's own motion. Each clip becomes one action in Blender.",
            view.first_clips().len()
        ))
        .on_disabled_hover_text("Only a KOTOR body shown from the games has clips to write.")
        .changed()
    {
        asked.push(format!(
            "export fbx clips {}",
            if clips { "on" } else { "off" }
        ));
    }
    let found = view.blender();
    ui.horizontal(|ui| {
        ui.label("Blender");
        ui.add(
            egui::TextEdit::singleline(&mut view.blender_typed)
                .hint_text(found.as_ref().map_or_else(
                    || "Not found: type its program's path".to_string(),
                    |path| theme::short_path(&path.display().to_string()),
                ))
                .desired_width(170.0),
        )
        .on_hover_text(found.as_ref().map_or_else(
            || "Blender's program was not found.".to_string(),
            |path| path.display().to_string(),
        ));
        if ui.button("Browse").clicked()
            && let Some(program) = rfd::FileDialog::new()
                .set_title("Blender's program")
                .pick_file()
        {
            asked.push(format!("blender path {}", program.display()));
        }
    });
    if let Some(watch) = &view.watch {
        let name = watch
            .file
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        if watch.changed {
            ui.colored_label(ui.visuals().warn_fg_color, format!("Blender saved {name}."));
            ui.horizontal(|ui| {
                if ui
                    .button("Import changes")
                    .on_hover_text(
                        "Take Blender's file in. A model project keeps its old source in \
                         source/history.",
                    )
                    .clicked()
                {
                    asked.push("blender import".to_string());
                }
                if ui.button("Ignore").clicked() {
                    asked.push("blender ignore".to_string());
                }
            });
        } else {
            ui.label(egui::RichText::new(format!("Watching {name} for Blender's saves.")).weak());
        }
    }
    let label = if view.exporting.is_some() {
        "Exporting…"
    } else {
        "Export FBX"
    };
    if ui
        .add_enabled(
            view.exporting.is_none() && found.is_some(),
            egui::Button::new("Open in Blender"),
        )
        .on_hover_text(
            "Write the model as FBX, then open it in Blender. In Blender, export over the same \
             file with Custom Properties ticked, and the viewer offers to take the changes in.",
        )
        .clicked()
    {
        asked.push(
            format!("blender open {}", view.fbx_typed.trim())
                .trim_end()
                .to_string(),
        );
    }
    if ui
        .add_enabled(view.exporting.is_none(), egui::Button::new(label))
        .on_hover_text(
            "Write the model as FBX for Blender, in meters with Z up, with its textures as PNG \
             files beside it.",
        )
        .clicked()
    {
        asked.push(
            format!("export fbx {}", view.fbx_typed.trim())
                .trim_end()
                .to_string(),
        );
    }
}

/// The timeline's In hand buttons: the first model held in a character's right hand,
/// posed as the game poses a character holding a gun. Each control asks
/// for the `hold` command an agent would send, into `asked`.
fn hold_section(ui: &mut egui::Ui, view: &mut ModelView, asked: &mut Vec<String>) {
    let body = view.first_is_body();
    let shown = view.hold.map(|(_, stance)| stance);
    let said = if body {
        "Each body shown holds K1's blaster rifle or blaster pistol, posed by the game's own \
         code. A weight that is wrong shows as a stretched or folded part."
    } else {
        "Carth holds the model at its origin, as the game holds a weapon. A compared model is \
         not shown while he holds it."
    };
    ui.label(egui::RichText::new(if body { "Pose" } else { "In hand" }).color(theme::TEXT_DIM))
        .on_hover_text(said);
    ui.horizontal(|ui| {
        for (stance, label, tip) in [
            (None, "Off", "Show the model alone."),
            (
                Some(Stance::Ready),
                "Ready",
                "The character stands ready, the gun at the hip.",
            ),
            (
                Some(Stance::Aimed),
                "Aimed",
                "The character aims, the gun raised before the eyes.",
            ),
            (
                Some(Stance::Shot),
                "Firing",
                "The character fires. The gun is at the peak of its kick.",
            ),
            (
                Some(Stance::Walking),
                "Walking",
                "The character walks with the gun held ready.",
            ),
            (
                Some(Stance::Running),
                "Running",
                "The character runs with the gun held ready.",
            ),
        ] {
            if ui
                .selectable_label(shown == stance, label)
                .on_hover_text(tip)
                .clicked()
                && shown != stance
            {
                asked.push(format!("hold {}", stance.map_or("off", stance_word)));
            }
        }
    });
    if let Some((grip, stance)) = view.hold {
        ui.horizontal(|ui| {
            for (other, label, tip) in [
                (
                    Grip::Rifle,
                    "Rifle",
                    "Held in both hands, the left hand under the barrel.",
                ),
                (Grip::Pistol, "Pistol", "Held in the right hand alone."),
            ] {
                if ui
                    .selectable_label(grip == other, label)
                    .on_hover_text(tip)
                    .clicked()
                    && grip != other
                {
                    asked.push(format!("hold {} {}", stance_word(stance), grip_word(other)));
                }
            }
        });
    }
    if !view.first_clips().is_empty() {
        ui.separator();
        clip_controls(ui, view, asked);
    } else if view.hold.is_some() && !view.motion.is_empty() {
        ui.separator();
        motion_controls(ui, view, asked);
    }
}

/// The panel's Properties: a row of tabs, and the tab shown under it. A tab
/// that does not fit the first model is left out (Transform, Mesh and Rig
/// need a model from a file).
fn properties(ui: &mut egui::Ui, view: &mut ModelView, asked: &mut Vec<String>) {
    let from_file = (view.parts.first()).is_some_and(|part| matches!(part.from, From::File { .. }));
    let shown: Vec<Tab> = (Tab::ALL.into_iter())
        .filter(|tab| from_file || matches!(tab, Tab::Model | Tab::Export))
        .collect();
    if !shown.contains(&view.tab) {
        view.tab = Tab::Model;
    }
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 30.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            for tab in shown {
                if theme::tab(ui, view.tab == tab, tab.label()).clicked() {
                    view.tab = tab;
                }
            }
        },
    );
    ui.separator();
    egui::ScrollArea::vertical()
        .id_salt("properties")
        .auto_shrink([false, false])
        .show(ui, |ui| match view.tab {
            Tab::Model => {
                facts_table(ui, view);
                ui.add_space(4.0);
                textures(ui, view);
            }
            Tab::Transform => adjust_section(ui, view, asked),
            Tab::Mesh => mesh_section(ui, view, asked),
            Tab::Rig => rig_section(ui, view, asked),
            Tab::Export => {
                theme::section(ui, "FBX");
                fbx_section(ui, view, asked);
                export_part(ui, view, asked);
            }
        });
}

/// The Outliner's rows: each model shown, and a model hung on a body
/// indented under that body. The first model, the one the tabs work on, is
/// marked. A click on another model makes it the first (`active`). A
/// right-click offers Make active, Hang on, Unhang, Open project and
/// Remove.
fn outliner_rows(
    ui: &mut egui::Ui,
    view: &ModelView,
    remove_one: &mut Option<usize>,
    asked: &mut Vec<String>,
) {
    fn add(view: &ModelView, at: usize, depth: usize, order: &mut Vec<(usize, usize)>) {
        order.push((at, depth));
        for child in 0..view.parts.len() {
            if child != at && view.hung_body(child) == Some(at) && depth < 4 {
                add(view, child, depth + 1, order);
            }
        }
    }
    let mut order = Vec::new();
    for at in 0..view.parts.len() {
        if view.hung_body(at).is_none() {
            add(view, at, 0, &mut order);
        }
    }
    let bodies: Vec<usize> = (0..view.parts.len())
        .filter(|&at| view.headhook_of(at).is_some())
        .collect();
    ui.spacing_mut().item_spacing.y = 2.0;
    for (at, depth) in order {
        let part = &view.parts[at];
        let detail = match (at, view.hung_body(at), &part.from) {
            (0, ..) => "active".to_string(),
            (_, Some(_), _) => "hung".to_string(),
            (_, None, From::Game(game)) => game_label(*game).to_string(),
            (_, None, From::File { .. }) if part.project.is_some() => "project".to_string(),
            (_, None, From::File { .. }) => "file".to_string(),
        };
        let row = ui
            .horizontal(|ui| {
                ui.add_space(depth as f32 * 16.0);
                theme::row(ui, at == 0, &part.shown(), &detail)
            })
            .inner
            .on_hover_text(format!(
                "{}\n{}. Click to make it the model the tabs work on. Right-click for more.",
                part.name,
                part.origin_label()
            ));
        if row.clicked() && at != 0 {
            asked.push(format!("active {}", at + 1));
        }
        row.context_menu(|ui| {
            if ui
                .add_enabled(at != 0, egui::Button::new("Make active"))
                .clicked()
            {
                asked.push(format!("active {}", at + 1));
                ui.close();
            }
            let others: Vec<usize> = bodies.iter().copied().filter(|&body| body != at).collect();
            if view.headhook_of(at).is_none() && !others.is_empty() {
                ui.menu_button("Hang on", |ui| {
                    for body in others {
                        let chosen = view.hung_body(at) == Some(body);
                        if ui
                            .selectable_label(chosen, view.parts[body].shown())
                            .clicked()
                        {
                            asked.push(format!("hang {} on {}", at + 1, body + 1));
                            ui.close();
                        }
                    }
                });
            }
            let heads: Vec<usize> = (0..view.parts.len())
                .filter(|&head| head != at && view.headhook_of(head).is_none())
                .collect();
            if view.headhook_of(at).is_some() && !heads.is_empty() {
                ui.menu_button("Hang here", |ui| {
                    for head in heads {
                        let chosen = view.hung_body(head) == Some(at);
                        if ui
                            .selectable_label(chosen, view.parts[head].shown())
                            .clicked()
                        {
                            asked.push(match chosen {
                                true => format!("unhang {}", head + 1),
                                false => format!("hang {} on {}", head + 1, at + 1),
                            });
                            ui.close();
                        }
                    }
                });
            }
            if view.hung_body(at).is_some() && ui.button("Unhang").clicked() {
                asked.push(format!("unhang {}", at + 1));
                ui.close();
            }
            if let Some(project) = &part.project
                && ui.button("Open project").clicked()
            {
                asked.push(format!("open project {}", project.name));
                ui.close();
            }
            if ui
                .add_enabled(at != 0, egui::Button::new("Remove"))
                .clicked()
            {
                *remove_one = Some(at);
                ui.close();
            }
        });
    }
    if view.parts.len() > 1 {
        ui.label(
            egui::RichText::new("Right-click a body or a head to hang one on the other.").weak(),
        );
    }
}

/// The tools along the view's left edge: Select, Move, Rotate and Scale for
/// the gizmo, Snap, and Undo. While the mesh is edited they work on the
/// selected vertices. They need a model from a file.
fn tool_strip(ui: &mut egui::Ui, view: &mut ModelView, asked: &mut Vec<String>) {
    let enabled = view.adjustable().is_some();
    let what = if view.editing {
        "the selected vertices"
    } else {
        "the model"
    };
    let size = egui::vec2(ui.available_width(), 30.0);
    for (tool, label, tip) in [
        (None, "Select", "No gizmo. (Q)".to_string()),
        (
            Some(GizmoTool::Move),
            "Move",
            format!("Drag {what} to move it. (W)"),
        ),
        (
            Some(GizmoTool::Rotate),
            "Rotate",
            format!("Turn {what} about its middle or origin. (E)"),
        ),
        (
            Some(GizmoTool::Scale),
            "Scale",
            format!("Scale {what} about its middle or origin. (R)"),
        ),
    ] {
        let button = egui::Button::new(label).selected(view.gizmo_tool == tool);
        if ui
            .add_enabled_ui(enabled, |ui| ui.add_sized(size, button))
            .inner
            .on_hover_text(tip)
            .clicked()
        {
            asked.push(format!("gizmo {}", GizmoTool::word(tool)));
        }
    }
    ui.separator();
    let snap = egui::Button::new("Snap").selected(view.snapping);
    if ui
        .add_enabled_ui(enabled, |ui| ui.add_sized(size, snap))
        .inner
        .on_hover_text("Move in steps of 1 cm, turn in steps of 15°, and scale in steps of 10%.")
        .clicked()
    {
        let word = if view.snapping { "off" } else { "on" };
        asked.push(format!("gizmo snap {word}"));
    }
    let undo = egui::Button::new("Undo");
    if ui
        .add_enabled_ui(enabled && !view.undo.is_empty(), |ui| {
            ui.add_sized(size, undo)
        })
        .inner
        .on_hover_text("Take back the last change. (Ctrl+Z)")
        .clicked()
    {
        asked.push("undo".to_string());
    }
}

/// The view's hints in its top left corner: the grid's spacing, and how the
/// mouse moves the camera.
fn view_hints(ctx: &egui::Context, view: &ModelView, free: egui::Rect) {
    let painter = ctx
        .layer_painter(egui::LayerId::new(
            egui::Order::Background,
            egui::Id::new("view hints"),
        ))
        .with_clip_rect(free);
    let fine = view.shown.size().max_element() < FINE_GRID_BELOW;
    let grid = if fine {
        "Grid lines are 1 m and 10 cm apart."
    } else {
        "Grid lines are 1 m apart."
    };
    let mouse = if view.editing {
        "Click or drag to select. Alt+drag to orbit. Right-drag to pan. Scroll to zoom. F frames \
         the models."
    } else {
        "Drag to orbit. Right-drag to pan. Scroll to zoom. F frames the models."
    };
    for (line, text) in [grid, mouse].into_iter().enumerate() {
        painter.text(
            free.min + egui::vec2(12.0, 10.0 + line as f32 * 18.0),
            egui::Align2::LEFT_TOP,
            text,
            egui::FontId::proportional(13.0),
            theme::TEXT_DIM,
        );
    }
}

/// The Mesh section: the wireframe, and editing the first model's mesh.
/// Each control asks for the command an agent would send, into `asked`.
fn mesh_section(ui: &mut egui::Ui, view: &mut ModelView, asked: &mut Vec<String>) {
    if !view.editing {
        ui.label(
            egui::RichText::new(
                "Choose Edit mesh in the top bar to select the model's vertices and move, turn, \
                 scale or delete them.",
            )
            .weak(),
        );
        if ui.add(theme::primary_button("Edit mesh")).clicked() {
            asked.push("mesh edit on".to_string());
        }
        return;
    }
    ui.horizontal(|ui| {
        for (label, words, tip) in [
            ("All", "select all", "Select every vertex. (A)"),
            ("None", "select none", "Select no vertex. (Alt+A)"),
            (
                "Linked",
                "select linked",
                "Grow the selection by the vertices joined to it by an edge. (L)",
            ),
            (
                "Invert",
                "select invert",
                "Select what is not selected, and not what is. (I)",
            ),
        ] {
            if ui.button(label).on_hover_text(tip).clicked() {
                asked.push(format!("mesh {words}"));
            }
        }
        if ui
            .add_enabled(
                !view.selection.is_empty(),
                egui::Button::new("Delete faces"),
            )
            .on_hover_text("Delete every triangle whose three corners are selected. (Delete or X)")
            .clicked()
        {
            asked.push("mesh delete".to_string());
        }
    });
    ui.horizontal(|ui| {
        ui.label("Soft selection");
        let mut radius = view.soft_radius;
        if ui
            .add(
                egui::Slider::new(&mut radius, 0.0..=0.3)
                    .suffix(" m")
                    .max_decimals(3),
            )
            .on_hover_text(
                "How far around the selection an edit reaches, fading out. 0 moves only the \
                 selection.",
            )
            .changed()
        {
            asked.push(format!("mesh soft {radius:.3}"));
        }
    });
    ui.label(format!("{} vertices are selected.", view.selection.len()));
    ui.label(
        egui::RichText::new(
            "Click a triangle to select its three corners, or click near a corner to select that \
             vertex alone. Shift+click adds to the selection, or takes away what is selected \
             already. Drag to select every vertex in a box, through the model. Alt+drag turns the camera. Move, turn or \
             scale the selection with the gizmo (W, E, R). Ctrl+Z takes a change back. The edits \
             are kept as the project's new source when Save in the top bar is pressed.",
        )
        .weak(),
    );
}

/// The Pose section's clip controls: the first body's KOTOR clips to choose
/// from, Play and Pause, and the clip's time. Each asks for the `clip`
/// command an agent would send, into `asked`.
fn clip_controls(ui: &mut egui::Ui, view: &mut ModelView, asked: &mut Vec<String>) {
    ui.horizontal(|ui| {
        ui.label("Clip");
        let shown = view.clip.clone().unwrap_or_else(|| "None".to_string());
        egui::ComboBox::from_id_salt("clip")
            .selected_text(shown)
            .width(170.0)
            .show_ui(ui, |ui| {
                if ui.selectable_label(view.clip.is_none(), "None").clicked() {
                    asked.push("clip off".to_string());
                }
                for clip in view.first_clips() {
                    let chosen = view.clip.as_deref() == Some(clip.name.as_str());
                    let label = format!("{}   {:.1} s", clip.name, clip.length);
                    if ui.selectable_label(chosen, label).clicked() && !chosen {
                        asked.push(format!("clip {}", clip.name));
                    }
                }
            });
    });
    motion_controls(ui, view, asked);
}

/// Play or Pause, and the time slider, for the clip or the posed bodies'
/// motion. Each asks for the `clip` command an agent would send, into
/// `asked`.
fn motion_controls(ui: &mut egui::Ui, view: &mut ModelView, asked: &mut Vec<String>) {
    if view.clip.is_none() && view.motion.is_empty() {
        return;
    }
    ui.horizontal(|ui| {
        let (label, word, tip) = match view.clip_playing {
            true => ("Pause", "pause", "Stop the motion where it is."),
            false => (
                "Play",
                "play",
                "Play the motion from where it is, in a loop.",
            ),
        };
        if ui.button(label).on_hover_text(tip).clicked() {
            asked.push(format!("clip {word}"));
        }
        if ui
            .button("Next frame")
            .on_hover_text("Stop the motion and show its next frame.")
            .clicked()
        {
            asked.push("clip next".to_string());
        }
    });
    if let Some(length) = view.motion_length().filter(|length| *length > 0.0) {
        ui.spacing_mut().slider_width = (ui.available_width() - 110.0).max(120.0);
        let mut at = view.clip_time;
        let slider = egui::Slider::new(&mut at, 0.0..=length)
            .suffix(" s")
            .max_decimals(2);
        let response = ui
            .add(slider)
            .on_hover_text("Stand the motion at this time.");
        // Only a change the user makes: the slider also reports one when it
        // rounds the running time, which would stop the motion each frame.
        let by_hand = response.dragged() || response.clicked() || response.has_focus();
        if response.changed() && by_hand {
            asked.push(format!("clip at {at:.3}"));
        }
    }
}

/// The models of the Rig section's game of `kind` (bodies or heads) whose
/// names, or who wears them, hold what is typed in that kind's field, as
/// buttons under it. A click fills the field with the model's name. None
/// while the field holds a model's whole name already.
fn rig_suggestions(ui: &mut egui::Ui, view: &mut ModelView, kind: model_list::Kind) {
    let typed = match kind {
        model_list::Kind::Head => view.rig_head_typed.trim().to_ascii_lowercase(),
        _ => view.rig_typed.trim().to_ascii_lowercase(),
    };
    if typed.is_empty() {
        return;
    }
    let matches = view
        .catalog
        .matching_kind(view.rig_game, &typed, Some(kind), SUGGESTIONS);
    if matches.iter().any(|model| model.name == typed) {
        return;
    }
    let mut chosen = None;
    ui.horizontal_wrapped(|ui| {
        for model in &matches {
            // Who wears it: the first 3 labels, the rest on hover.
            let labels: Vec<&str> = model
                .label
                .split(' ')
                .filter(|word| !word.is_empty())
                .collect();
            let shown = match labels.len() {
                0 => model.name.clone(),
                1..=3 => format!("{}   {}", model.name, labels.join(", ")),
                more => format!(
                    "{}   {} and {} more",
                    model.name,
                    labels[..3].join(", "),
                    more - 3
                ),
            };
            let button = ui.small_button(shown);
            let button = match labels.len() > 3 {
                true => button.on_hover_text(labels.join(", ")),
                false => button,
            };
            if button.clicked() {
                chosen = Some(model.name.clone());
            }
        }
        if matches.is_empty() {
            ui.label(
                egui::RichText::new(format!(
                    "No {} matches.",
                    kind.single().to_ascii_lowercase()
                ))
                .weak(),
            );
        }
    });
    if let Some(name) = chosen {
        match kind {
            model_list::Kind::Head => view.rig_head_typed = name,
            _ => view.rig_typed = name,
        }
    }
}

/// While the Head field is empty and the Body field names a body of the
/// catalog: the heads worn with that body, as buttons. A head is worn with
/// it where the game's appearance table gives both one wearer, such as
/// `Party_NPC_Carth` for `p_carthba` and `p_carthh`. A click fills the
/// Head field. A body worn by many shows its first `SUGGESTIONS` heads.
fn worn_heads(ui: &mut egui::Ui, view: &mut ModelView) {
    if !view.rig_head_typed.trim().is_empty() {
        return;
    }
    let body = view.rig_typed.trim().to_ascii_lowercase();
    let game = view.rig_game;
    let models = || {
        (view.catalog.models.iter())
            .filter(move |(of, _)| *of == game)
            .flat_map(|(_, models)| models)
    };
    let Some(listed) =
        models().find(|model| model.name == body && model.kind == model_list::Kind::Body)
    else {
        return;
    };
    let wearers: Vec<&str> = listed
        .label
        .split(' ')
        .filter(|word| !word.is_empty())
        .collect();
    if wearers.is_empty() {
        return;
    }
    let heads: Vec<String> = models()
        .filter(|model| model.kind == model_list::Kind::Head)
        .filter(|model| model.label.split(' ').any(|who| wearers.contains(&who)))
        .take(SUGGESTIONS)
        .map(|model| model.name.clone())
        .collect();
    if heads.is_empty() {
        return;
    }
    let mut chosen = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Worn with").weak());
        for head in &heads {
            if ui.small_button(head).clicked() {
                chosen = Some(head.clone());
            }
        }
    });
    if let Some(head) = chosen {
        view.rig_head_typed = head;
    }
}

/// Whether a model project named `name` exists already.
fn project_taken(name: &str) -> bool {
    let name = name.trim();
    !name.is_empty()
        && model_edit::project::root(|var| std::env::var(var).ok())
            .is_some_and(|root| root.join(name).join("model.toml").is_file())
}

/// A model project's name made from a file's name: lowercase, with every
/// character a project name may not hold made a hyphen, at most 64
/// characters, and without its file ending.
fn suggested_project_name(file: &str) -> String {
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    let mut name: String = (stem.to_ascii_lowercase().chars())
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    name.truncate(64);
    let name = name.trim_matches('-').to_string();
    if name.is_empty() {
        "model".to_string()
    } else {
        name
    }
}

/// The Rig section: the model project's model bound to a KOTOR body's
/// skeleton (`rig`). Each control asks for the command an agent would send,
/// into `asked`.
fn rig_section(ui: &mut egui::Ui, view: &mut ModelView, asked: &mut Vec<String>) {
    if view
        .parts
        .first()
        .is_some_and(|part| part.project.is_none())
    {
        // The rigged model becomes a project's source, so a model that is
        // not kept in a project yet is kept in one first.
        if project_taken(&view.project_typed) {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!(
                    "A model project named {} already exists. Choose another name, or open that \
                     project from the picker to rig it again.",
                    view.project_typed.trim()
                ),
            );
        }
        ui.label(
            egui::RichText::new(
                "The rigged model is kept as a model project, so the model is first kept in the project named in the top bar.",
            )
            .weak(),
        );
    }
    ui.horizontal(|ui| {
        ui.selectable_value(&mut view.rig_game, Game::Kotor1, "KOTOR 1");
        ui.selectable_value(&mut view.rig_game, Game::Kotor2, "KOTOR 2");
        ui.add(
            egui::TextEdit::singleline(&mut view.rig_typed)
                .hint_text("Body, such as n_sithsoldier")
                .desired_width(160.0),
        );
        let has_project = view
            .parts
            .first()
            .is_some_and(|part| part.project.is_some());
        let name_ok = has_project
            || (model_edit::project::name_problem(&view.project_typed).is_none()
                && !project_taken(&view.project_typed));
        let ready = !view.rig_typed.trim().is_empty() && view.exporting.is_none() && name_ok;
        let label = if has_project {
            "Rig"
        } else {
            "Create project and rig"
        };
        if ui
            .add_enabled(ready, theme::primary_button(label))
            .on_hover_text("Bind the model to this body's skeleton.")
            .on_disabled_hover_text(
                "Enter a body, and a project name: lowercase letters, digits, hyphens and \
                 underscores.",
            )
            .clicked()
        {
            if !has_project {
                asked.push(format!("project create {}", view.project_typed.trim()));
            }
            let head = view.rig_head_typed.trim();
            let with = match (head.is_empty(), view.rig_head_new) {
                (true, _) => String::new(),
                (false, true) => format!(" with {head} new"),
                (false, false) => format!(" with {head} keep"),
            };
            asked.push(format!(
                "rig {} {}{with}",
                view.rig_game.key(),
                view.rig_typed.trim()
            ));
        }
    });
    rig_suggestions(ui, view, model_list::Kind::Body);
    ui.horizontal(|ui| {
        ui.label("Head");
        ui.add(
            egui::TextEdit::singleline(&mut view.rig_head_typed)
                .hint_text("For a body with a separate head, such as p_carthh")
                .desired_width(220.0),
        )
        .on_hover_text(
            "The head the body is worn with. The model is scaled to the body's height with \
             this head on, and cut at the neck.",
        );
    });
    rig_suggestions(ui, view, model_list::Kind::Head);
    worn_heads(ui, view);
    let has_head = !view.rig_head_typed.trim().is_empty();
    ui.add_enabled_ui(has_head, |ui| {
        ui.horizontal(|ui| {
            ui.radio_value(&mut view.rig_head_new, false, "Keep the game's head")
                .on_hover_text(
                    "Leave the model's head out, so the game's own head sits on the new body.",
                )
                .on_disabled_hover_text("Fill in the Head field first.");
            ui.radio_value(&mut view.rig_head_new, true, "New head")
                .on_hover_text(
                    "Make the model's head a head model of its own, in a model project named \
                     after this one with -head.",
                )
                .on_disabled_hover_text("Fill in the Head field first.");
        });
    });
    // Fitting the collar to the game's neck, or only the cut, for a
    // creator who fits it by hand.
    let fit = (view.parts.first())
        .and_then(|part| part.project.as_ref())
        .is_none_or(|project| project.fit_neck);
    let mut on = fit;
    if ui
        .add_enabled(
            has_head && !view.rig_head_new,
            egui::Checkbox::new(&mut on, "Fit the collar to the game's neck"),
        )
        .on_hover_text(
            "On, the rig bends the body's collar in to meet the game head's neck, and closes \
             any gap left with a band. Off, the body is only cut at the neck, so the collar can \
             be fitted by hand in Edit mesh or in Blender.",
        )
        .on_disabled_hover_text("Only a rig that keeps the game's head fits the collar.")
        .changed()
    {
        asked.push(format!("rig neck {}", if on { "on" } else { "off" }));
    }
    if !has_head {
        ui.label(
            egui::RichText::new(
                "Leave the Head field empty for a body whose own meshes include its head, such \
                 as n_sithsoldier. For a body the game hangs a head on, such as p_carthbb, fill \
                 it in.",
            )
            .weak(),
        );
    }
    if view.first_bones().is_some() {
        let fitted = (view.parts.first())
            .and_then(|part| part.project.as_ref())
            .map_or(0, |project| project.fits.len());
        ui.horizontal(|ui| {
            match &view.joint {
                Some(joint) => {
                    ui.label(format!("Joint {joint}"));
                    if ui
                        .button("Reset joint")
                        .on_hover_text("Put this joint back where the skeleton has it.")
                        .clicked()
                    {
                        asked.push(format!("joint {joint} reset"));
                    }
                }
                None => {
                    ui.label("No joint is picked.");
                }
            }
            if ui
                .add_enabled(fitted > 0, egui::Button::new("Reset all"))
                .on_hover_text("Put every joint back where the skeleton has it.")
                .clicked()
            {
                asked.push("joint reset".to_string());
            }
        });
        ui.label(
            egui::RichText::new(format!(
                "{fitted} joints are fitted by hand. With Bones shown, click a joint to pick it, \
                 then turn, move or scale it with the gizmo (E, W, R) until it stands where the \
                 model's own joint is. Every joint under it moves with it. The next rig binds the \
                 model to the fitted joints. Ctrl+Z takes a change back."
            ))
            .weak(),
        );
        let keep = (view.parts.first())
            .and_then(|part| part.project.as_ref())
            .is_some_and(|project| project.keep_joints);
        let mut on = keep;
        if ui
            .checkbox(&mut on, "Keep the fitted joints")
            .on_hover_text(
                "On, the rigged body keeps its joints where they are fitted, so it keeps the \
                 model's proportions, such as longer arms or legs. Off, the joints stay where the \
                 KOTOR body has them, and the model is carried onto them. Only where the joints \
                 stand is kept. Their turns stay the KOTOR body's, as the clips set them.",
            )
            .changed()
        {
            asked.push(format!("rig keep {}", if on { "on" } else { "off" }));
        }
    }
    // Going back to the source before the last rig, or other change of
    // source.
    let has_project = (view.parts.first()).is_some_and(|part| part.project.is_some());
    if ui
        .add_enabled(
            has_project,
            egui::Button::new("Restore the previous source"),
        )
        .on_hover_text(
            "Go back to the model as it was before the last rig, Blender import or saved mesh \
             edits, with the settings it had then. The source it has now is kept in the \
             project's history, so pressing this again goes forward.",
        )
        .clicked()
    {
        asked.push("rig back".to_string());
    }
    let weights = match view.blender() {
        Some(_) => "Blender's automatic weights",
        None => "kjk's own weights (Blender was not found)",
    };
    ui.label(
        egui::RichText::new(format!(
            "The model is bound to the KOTOR body's or head's skeleton with {weights}. It is \
             scaled to that model's height, and a body's arm bones are fitted to its arms \
             first. Metal forearm \
             plates and a metal helmet stay rigid. The rigged model becomes the project's \
             source, and the old source is kept in the project's history. Turn the model to \
             face +Y first, as the KOTOR bodies face."
        ))
        .weak(),
    );
}

/// The Transform tab: the model from a file scaled, turned, and given its
/// origin. Each control asks for the command an agent would send, into
/// `asked`.
fn adjust_section(ui: &mut egui::Ui, view: &mut ModelView, asked: &mut Vec<String>) {
    if let Some(picked) = &view.picking {
        let what = match picked {
            Picked::Origin => "the origin".to_string(),
            Picked::Hook(name) => format!("the hook {name}"),
        };
        ui.colored_label(
            ui.visuals().warn_fg_color,
            format!(
                "Click the model where {what} goes. The point is the middle of the part \
                 clicked, as seen from the camera. Press Esc to stop."
            ),
        );
    }
    let project = (view.adjustable())
        .and_then(|at| view.parts[at].project.as_ref())
        .map(|project| (project.name.clone(), project.folder.display().to_string()));
    match project {
        Some(_) => {}
        None => {
            ui.label(
                egui::RichText::new(
                    "This model is not kept yet. Name its project in the top bar and press Create \
                     project. Changes are lost when the viewer closes, until a project is created.",
                )
                .weak(),
            );
        }
    }
    let two = view.parts.len() > 1;
    ui.horizontal(|ui| {
        ui.label("Scale");
        let typed = ui.add(
            egui::DragValue::new(&mut view.scale_typed)
                .speed(0.005)
                .range(0.001..=MOST_SCALE)
                .max_decimals(4)
                .prefix("×"),
        );
        if typed.drag_stopped() || typed.lost_focus() {
            asked.push(format!("scale {}", view.scale_typed));
        }
        if ui
            .add_enabled(two, egui::Button::new("Match"))
            .on_hover_text("Scale the model so its longest side is as long as the other model's.")
            .clicked()
        {
            asked.push("scale match".to_string());
        }
    });
    egui::Grid::new("turns").num_columns(3).show(ui, |ui| {
        for axis in ["X", "Y", "Z"] {
            ui.label(format!("Turn around {axis}"));
            if ui.small_button("−90°").clicked() {
                asked.push(format!("turn {axis} -90"));
            }
            if ui.small_button("+90°").clicked() {
                asked.push(format!("turn {axis} 90"));
            }
            ui.end_row();
        }
    });
    ui.horizontal(|ui| {
        ui.label("Origin");
        if ui
            .button("Center")
            .on_hover_text("Move the origin to the center of the model's box.")
            .clicked()
        {
            asked.push("origin center".to_string());
        }
        if ui
            .button("Bottom center")
            .on_hover_text("Move the origin to the middle of the bottom of the model's box.")
            .clicked()
        {
            asked.push("origin bottom".to_string());
        }
        let waiting = view.picking == Some(Picked::Origin);
        if ui
            .selectable_label(waiting, "Pick")
            .on_hover_text("Click the model where the origin goes.")
            .clicked()
        {
            asked.push(if waiting { "pick off" } else { "pick origin" }.to_string());
        }
    });
    ui.horizontal(|ui| {
        for value in &mut view.origin_typed {
            ui.add(
                egui::DragValue::new(value)
                    .speed(0.005)
                    .max_decimals(3)
                    .suffix(" m"),
            );
        }
        if ui
            .button("Set origin")
            .on_hover_text("Move the origin to the point shown at these X, Y and Z.")
            .clicked()
        {
            let [x, y, z] = view.origin_typed;
            asked.push(format!("origin {x} {y} {z}"));
        }
    });
    egui::Grid::new("nudges").num_columns(5).show(ui, |ui| {
        for axis in ["x", "y", "z"] {
            ui.label(format!("Move origin along {}", axis.to_ascii_uppercase()));
            for (step, label) in [
                (-0.01, "−1 cm"),
                (-0.001, "−1 mm"),
                (0.001, "+1 mm"),
                (0.01, "+1 cm"),
            ] {
                if ui
                    .small_button(label)
                    .on_hover_text(format!(
                        "Move the origin {label} along {}. The model moves the other way.",
                        axis.to_ascii_uppercase()
                    ))
                    .clicked()
                {
                    asked.push(format!("origin move {axis} {step}"));
                }
            }
            ui.end_row();
        }
    });
    if ui
        .button("Reset")
        .on_hover_text("Show the model as the file has it.")
        .clicked()
    {
        asked.push("reset".to_string());
    }
    ui.label(
        egui::RichText::new(
            "The origin is the point the game holds and places the model by. For a weapon, \
             it is the grip.",
        )
        .weak(),
    );
    hooks_part(ui, view, asked);
}

/// The Export section: the model's and the texture's names, the textures'
/// size, KOTOR's shine, and where the files go. Shown once the model is a
/// model project.
fn export_part(ui: &mut egui::Ui, view: &mut ModelView, asked: &mut Vec<String>) {
    let has_project = (view.adjustable()).is_some_and(|at| view.parts[at].project.is_some());
    if !has_project {
        return;
    }
    ui.add_space(6.0);
    theme::section(ui, "Export");
    // A field's label, as wide as the others, so the fields line up.
    let label = |ui: &mut egui::Ui, text: &str| {
        ui.allocate_ui_with_layout(
            egui::vec2(100.0, theme::CONTROL),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_width(100.0);
                ui.label(text)
            },
        )
        .inner
    };
    let mut typed_in = None;
    ui.horizontal(|ui| {
        label(ui, "Model name").on_hover_text(
            "The name the model is written under. A name of the games' own models replaces that \
             model everywhere the games use it.",
        );
        let field =
            ui.add(egui::TextEdit::singleline(&mut view.export_typed.model).desired_width(170.0));
        if field.gained_focus() || field.changed() {
            typed_in = Some(ExportField::Model);
        }
    });
    export_suggestions(ui, view, ExportField::Model, asked);
    ui.horizontal(|ui| {
        label(ui, "Texture name").on_hover_text(
            "The name the texture is written under. A name of the games' own textures replaces \
             that texture everywhere the games use it.",
        );
        let field =
            ui.add(egui::TextEdit::singleline(&mut view.export_typed.texture).desired_width(170.0));
        if field.gained_focus() || field.changed() {
            typed_in = Some(ExportField::Texture);
        }
    });
    export_suggestions(ui, view, ExportField::Texture, asked);
    ui.horizontal(|ui| {
        label(ui, "Supermodel").on_hover_text(
            "For a body: the model its animations come from, such as s_female02 for K1's Sith \
             trooper. Empty for the one the source names.",
        );
        let field = ui.add(
            egui::TextEdit::singleline(&mut view.export_typed.supermodel)
                .hint_text("As the source names it")
                .desired_width(170.0),
        );
        if field.gained_focus() || field.changed() {
            typed_in = Some(ExportField::Supermodel);
        }
    });
    export_suggestions(ui, view, ExportField::Supermodel, asked);
    // A body's own clips, such as ones made in Blender, go into the model.
    let own_clips: Vec<String> = (view.adjustable())
        .and_then(|at| view.parts[at].scene.models.first())
        .filter(|placed| model_edit::export::is_body(&placed.ir))
        .into_iter()
        .flat_map(|placed| placed.ir.animations.iter())
        .map(|clip| clip.name.clone())
        .collect();
    if !own_clips.is_empty() {
        let names = if own_clips.len() > 4 {
            format!(
                "{} and {} more",
                own_clips[..3].join(", "),
                own_clips.len() - 3
            )
        } else {
            own_clips.join(", ")
        };
        let said = match own_clips.len() {
            1 => format!(
                "This body has a clip of its own, {names}. The export writes it into the model \
                 if it moves the body differently from the supermodel's clip of the same name. \
                 The game then plays it instead of the supermodel's."
            ),
            count => format!(
                "This body has {count} clips of its own: {names}. The export writes each one \
                 that moves the body differently from the supermodel's clip of the same name, \
                 and leaves out the others. The game plays a written clip instead of the \
                 supermodel's."
            ),
        };
        ui.label(egui::RichText::new(said).weak());
    }
    ui.horizontal(|ui| {
        label(ui, "Texture size");
        egui::ComboBox::from_id_salt("export size")
            .selected_text(match view.export_typed.size {
                None => "As is".to_string(),
                Some(pixels) => format!("{pixels} px"),
            })
            .show_ui(ui, |ui| {
                for size in [None, Some(2048), Some(1024)] {
                    let shown = size.map_or_else(|| "As is".to_string(), |px| format!("{px} px"));
                    ui.selectable_value(&mut view.export_typed.size, size, shown);
                }
            });
    });
    ui.horizontal(|ui| {
        label(ui, "Also as")
            .on_hover_text("Each name gets a copy of the model, drawn with the same textures.");
        let typed = ui.add(
            egui::TextEdit::singleline(&mut view.also_typed)
                .hint_text("More model names")
                .desired_width(170.0),
        );
        if typed.gained_focus() || typed.changed() {
            typed_in = Some(ExportField::Also);
        }
        if typed.lost_focus() {
            let names = view
                .also_typed
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            asked.push(if names.is_empty() {
                "export also none".to_string()
            } else {
                format!("export also {names}")
            });
        }
        if ui
            .button("Variants")
            .on_hover_text(
                "Fill in the games' other models of this name with other digits at its end, \
                 such as w_blstrrfl_002 for w_blstrrfl_001.",
            )
            .clicked()
        {
            asked.push("export also variants".to_string());
        }
    });
    export_suggestions(ui, view, ExportField::Also, asked);
    if typed_in.is_some() {
        view.export_suggest = typed_in;
    }
    ui.checkbox(&mut view.export_typed.shine, "KOTOR shine")
        .on_hover_text(
            "Make the metallic map into the texture's alpha, with a TXI, so metal shines in the \
             original look.",
        );
    let problems = [&view.export_typed.model, &view.export_typed.texture]
        .map(|name| model_edit::export::resref_problem(name));
    if let Some(problem) = problems.iter().flatten().next() {
        ui.label(
            egui::RichText::new(format!(
                "The model's and the texture's names cannot be used. For each name, {problem}."
            ))
            .small()
            .color(ui.visuals().warn_fg_color),
        );
    }
    let replaced = (view.catalog.models.iter())
        .filter(|(game, _)| *game != Game::JediAcademy)
        .any(|(_, models)| {
            models
                .iter()
                .any(|model| model.name == view.export_typed.model)
        });
    if replaced {
        ui.label(
            egui::RichText::new(format!(
                "The games have a model named {}. The export replaces it everywhere it is used.",
                view.export_typed.model
            ))
            .small()
            .color(ui.visuals().warn_fg_color),
        );
    }
    ui.horizontal(|ui| {
        ui.radio_value(&mut view.export_to_level, false, "Mod folder");
        ui.radio_value(&mut view.export_to_level, true, "Level project");
    });
    if view.export_to_level {
        egui::ComboBox::from_id_salt("export level")
            .selected_text(if view.export_level.is_empty() {
                "Select level project"
            } else {
                view.export_level.as_str()
            })
            .show_ui(ui, |ui| {
                for found in crate::picker::projects() {
                    let label = format!("{}   {} {}", found.name, found.game, found.module);
                    ui.selectable_value(&mut view.export_level, found.name.clone(), label);
                }
            });
    } else {
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut view.export_folder).desired_width(200.0));
            if ui.button("Browse").clicked()
                && let Some(folder) = rfd::FileDialog::new()
                    .set_title("Export into folder")
                    .pick_folder()
            {
                view.export_folder = folder.display().to_string();
            }
        });
    }
    let ready = problems.iter().all(Option::is_none)
        && (!view.export_to_level || !view.export_level.is_empty())
        && view.exporting.is_none();
    let label = if view.exporting.is_some() {
        "Exporting…"
    } else {
        "Export"
    };
    if ui
        .add_enabled(ready, theme::primary_button(label))
        .on_hover_text("Write the model, its textures and its maps.")
        .clicked()
    {
        let ExportSettings {
            model,
            texture,
            size,
            shine,
            also,
            supermodel,
        } = view.export_typed.clone();
        asked.push(if supermodel.trim().is_empty() {
            "export supermodel source".to_string()
        } else {
            format!("export supermodel {}", supermodel.trim())
        });
        asked.push(if also.is_empty() {
            "export also none".to_string()
        } else {
            format!("export also {}", also.join(" "))
        });
        asked.push(format!("export name {model} {texture}"));
        asked.push(format!(
            "export size {}",
            size.map_or_else(|| "full".to_string(), |px| px.to_string())
        ));
        asked.push(format!("export shine {}", if shine { "on" } else { "off" }));
        if view.export_to_level {
            asked.push(format!("export level {}", view.export_level));
        } else {
            asked.push(format!("export mod {}", view.export_folder));
        }
    }
}

/// The names suggested under the Export field `field`, as a list of rows, while it is the one
/// last typed in: KOTOR 1's and KOTOR 2's models, or their textures for the
/// Texture name field, whose names hold what is typed (for Also as, its
/// last name). Each button shows the name, then its kind, who wears it and
/// the games that have it. A click puts the name in the field. None while
/// the field holds a name found whole.
fn export_suggestions(
    ui: &mut egui::Ui,
    view: &mut ModelView,
    field: ExportField,
    asked: &mut Vec<String>,
) {
    if view.export_suggest != Some(field) {
        return;
    }
    let typed = match field {
        ExportField::Model => view.export_typed.model.clone(),
        ExportField::Texture => view.export_typed.texture.clone(),
        ExportField::Supermodel => view.export_typed.supermodel.clone(),
        // After a space, a new name is begun, and nothing is typed of it.
        ExportField::Also if view.also_typed.ends_with(char::is_whitespace) => String::new(),
        ExportField::Also => (view.also_typed.split_whitespace().last())
            .unwrap_or("")
            .to_string(),
    };
    let typed = typed.trim().to_ascii_lowercase();
    if typed.is_empty() {
        return;
    }
    let textures = field == ExportField::Texture;
    let key = (
        field,
        typed.clone(),
        view.catalog.models.len() + view.catalog.textures.len(),
    );
    let found = match &view.suggested {
        Some((known, found)) if *known == key => found.clone(),
        _ => {
            let found = (view.catalog).kotor_names(
                &typed,
                textures,
                field == ExportField::Supermodel,
                SUGGESTIONS,
            );
            view.suggested = Some((key, found.clone()));
            found
        }
    };
    if found.iter().any(|(name, _)| *name == typed) {
        return;
    }
    let mut chosen = None;
    ui.horizontal(|ui| {
        ui.add_space(100.0);
        ui.vertical(|ui| {
            ui.set_max_width(360.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            for (name, about) in &found {
                if theme::suggestion(ui, name, about)
                    .on_hover_text(about)
                    .clicked()
                {
                    chosen = Some(name.clone());
                }
            }
            if found.is_empty() {
                let read = view
                    .catalog
                    .models
                    .iter()
                    .any(|(game, _)| *game != Game::JediAcademy);
                let said = match (read, textures) {
                    (false, _) => "The games' names are still being read.",
                    (true, true) => "No texture of KOTOR 1 or KOTOR 2 matches.",
                    (true, false) => "No model of KOTOR 1 or KOTOR 2 matches.",
                };
                ui.label(egui::RichText::new(said).weak());
            }
        });
    });
    let Some(name) = chosen else {
        return;
    };
    match field {
        ExportField::Model => view.export_typed.model = name,
        ExportField::Texture => view.export_typed.texture = name,
        ExportField::Supermodel => view.export_typed.supermodel = name,
        ExportField::Also => {
            let mut names: Vec<&str> = view.also_typed.split_whitespace().collect();
            names.pop();
            names.push(&name);
            let names = names.join(" ");
            asked.push(format!("export also {names}"));
            view.also_typed = names;
        }
    }
    view.export_suggest = None;
}

/// The Hooks part of the Transform tab: each hook with its point as shown
/// and Remove, and a hook set by name, at the muzzle or at a typed point.
fn hooks_part(ui: &mut egui::Ui, view: &mut ModelView, asked: &mut Vec<String>) {
    ui.add_space(4.0);
    ui.label("Hooks");
    let shown: Vec<(String, Vec3)> = (view.adjustable())
        .map(|at| {
            let part = &view.parts[at];
            (part.hooks.iter())
                .map(|(name, point)| (name.clone(), part.shown_hook(*point)))
                .collect()
        })
        .unwrap_or_else(Vec::new);
    if shown.is_empty() {
        ui.label(egui::RichText::new("No hooks.").weak());
    }
    for (name, at) in shown {
        ui.horizontal(|ui| {
            ui.label(format!("{name}   {:.3}, {:.3}, {:.3} m", at.x, at.y, at.z));
            if ui.small_button("Remove").clicked() {
                asked.push(format!("unhook {name}"));
            }
        });
    }
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut view.hook_typed)
                .hint_text("Hook name")
                .desired_width(110.0),
        );
        let named = model_edit::project::hook_problem(&view.hook_typed).is_none();
        if ui
            .add_enabled(named, egui::Button::new("Muzzle"))
            .on_hover_text(
                "Set the hook at the far end of the model's longest side, where a gun's shots \
                 leave it.",
            )
            .clicked()
        {
            asked.push(format!("hook {} muzzle", view.hook_typed));
        }
        let waiting = view.picking == Some(Picked::Hook(view.hook_typed.clone()));
        if ui
            .add_enabled(named, egui::Button::selectable(waiting, "Pick"))
            .on_hover_text("Click the model where the hook goes.")
            .clicked()
        {
            asked.push(if waiting {
                "pick off".to_string()
            } else {
                format!("pick hook {}", view.hook_typed)
            });
        }
    });
    ui.horizontal(|ui| {
        for value in &mut view.hook_point_typed {
            ui.add(
                egui::DragValue::new(value)
                    .speed(0.005)
                    .max_decimals(3)
                    .suffix(" m"),
            );
        }
        let named = model_edit::project::hook_problem(&view.hook_typed).is_none();
        if ui
            .add_enabled(named, egui::Button::new("Set hook"))
            .on_hover_text("Set the hook at the point shown at these X, Y and Z.")
            .clicked()
        {
            let [x, y, z] = view.hook_point_typed;
            asked.push(format!("hook {} {x} {y} {z}", view.hook_typed));
        }
    });
    ui.label(
        egui::RichText::new(
            "A gun needs a bullethook where its shots leave it. Hooks are named in lowercase.",
        )
        .weak(),
    );
}

/// The table of each model's size and counts. With two models, the
/// second's ratio to the first's has a column of its own. With more, each
/// value shows its ratio to the first's on hover.
fn facts_table(ui: &mut egui::Ui, view: &ModelView) {
    for (at, part) in view.parts.iter().enumerate() {
        let from = part.origin_label();
        let on = view.hung_body(at).map(|body| {
            format!(
                "On the headhook of {} ({})",
                view.parts[body].shown(),
                body + 1
            )
        });
        let place = match (at, view.layout) {
            _ if on.is_some() => on.as_deref().unwrap_or(""),
            (0, _) => "At the origin",
            (1, Layout::SideBySide) => "Beside the first, along X",
            (_, Layout::SideBySide) => "Beside the one before, along X",
            (_, Layout::Overlay) => "At the origin, over the first",
        };
        ui.label(egui::RichText::new(format!("{} ({})", part.shown(), at + 1)).strong())
            .on_hover_text(&part.name);
        ui.label(egui::RichText::new(format!("{from}. {place}.")).weak());
    }
    let first = &view.parts[0].facts;
    let second = view.parts.get(1).map(|part| &part.facts);
    let many = view.parts.len() > 2;
    let rows = |facts: &Facts| {
        let size = facts.size();
        [
            (size.x, format!("{:.3} m", size.x)),
            (size.y, format!("{:.3} m", size.y)),
            (size.z, format!("{:.3} m", size.z)),
            (facts.triangles as f32, facts.triangles.to_string()),
            (facts.vertices as f32, facts.vertices.to_string()),
            (facts.meshes as f32, facts.meshes.to_string()),
        ]
    };
    let labels = [
        "Width (X)",
        "Depth (Y)",
        "Height (Z)",
        "Triangles",
        "Vertices",
        "Meshes",
    ];
    ui.add_space(4.0);
    egui::Grid::new("model facts")
        .num_columns(match (second, many) {
            (_, true) => 1 + view.parts.len(),
            (Some(_), false) => 4,
            (None, false) => 2,
        })
        .striped(true)
        .show(ui, |ui| {
            if second.is_some() {
                ui.label("");
                for part in &view.parts {
                    ui.strong(part.shown()).on_hover_text(&part.name);
                }
                if !many {
                    ui.strong("Ratio")
                        .on_hover_text("The second model's size over the first's.");
                }
                ui.end_row();
            }
            let firsts = rows(first);
            let seconds = second.map(rows);
            let others: Vec<_> = view
                .parts
                .iter()
                .skip(1)
                .map(|part| rows(&part.facts))
                .collect();
            for (row, label) in labels.iter().enumerate() {
                ui.label(*label);
                ui.label(&firsts[row].1);
                if many {
                    // Each other model's value, and its ratio to the first's
                    // on hover.
                    for other in &others {
                        let over = ratio(other[row].0, firsts[row].0).unwrap_or_else(String::new);
                        ui.label(&other[row].1)
                            .on_hover_text(format!("{over} of the first model's"));
                    }
                } else if let Some(seconds) = &seconds {
                    ui.label(&seconds[row].1);
                    ui.label(ratio(seconds[row].0, firsts[row].0).unwrap_or_else(String::new));
                }
                ui.end_row();
            }
        });
}

/// Each model's textures, a missing one marked. A file's model shows what
/// the file says about itself and every map of its materials instead.
fn textures(ui: &mut egui::Ui, view: &ModelView) {
    for part in &view.parts {
        if let From::File { source, materials } = &part.from {
            file_facts(ui, part, source, materials, view.parts.len() == 1);
            continue;
        }
        let facts = &part.facts;
        let title = format!("Textures of {} ({})", part.shown(), facts.textures.len());
        egui::CollapsingHeader::new(title)
            .id_salt(&part.name)
            .default_open(view.parts.len() == 1)
            .show(ui, |ui| {
                for texture in &facts.textures {
                    if facts.missing.contains(texture) {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            format!("{texture} (missing)"),
                        );
                    } else {
                        ui.label(texture);
                    }
                }
            });
    }
}

/// What a file says about itself, and each of its materials with every map
/// it names. Only the base color is drawn: kjk draws the games' look,
/// which has no normal, roughness or metallic maps.
fn file_facts(
    ui: &mut egui::Ui,
    part: &Part,
    source: &model_edit::Source,
    materials: &[model_edit::MaterialFacts],
    open: bool,
) {
    let title = format!("File {}", part.shown());
    egui::CollapsingHeader::new(title)
        .id_salt(&part.name)
        .default_open(open)
        .show(ui, |ui| {
            egui::Grid::new(("file facts", &part.name))
                .num_columns(2)
                .show(ui, |ui| {
                    ui.label("Made in");
                    ui.label(&source.creator);
                    ui.end_row();
                    ui.label("Unit");
                    ui.label(unit_label(source.unit_meters));
                    ui.end_row();
                    ui.label("Up axis");
                    ui.label(source.up);
                    ui.end_row();
                });
            ui.label(
                egui::RichText::new("Shown in meters with Z up, as the KOTOR games are.").weak(),
            );
            for material in materials {
                ui.label(format!("Material {}", material.name));
                for (property, file) in &material.maps {
                    let file_stem = file
                        .rsplit_once('.')
                        .map_or(file.as_str(), |(stem, _)| stem);
                    let drawn = (material.drawn.as_deref())
                        .and_then(|key| key.strip_prefix(model_edit::TEXTURE_PREFIX))
                        .is_some_and(|stem| file_stem.eq_ignore_ascii_case(stem));
                    let state = if drawn { "drawn" } else { "not drawn" };
                    ui.label(format!("    {property}: {file} ({state})"));
                }
            }
            for missing in &part.facts.missing {
                ui.colored_label(ui.visuals().warn_fg_color, format!("Missing: {missing}"));
            }
            for note in &source.notes {
                ui.colored_label(ui.visuals().warn_fg_color, note);
            }
        });
}

/// A file's unit in words: centimeters, meters, inches, or the number.
fn unit_label(meters: f64) -> String {
    let near = |value: f64| (meters - value).abs() < 1e-9;
    if near(0.01) {
        "1 cm".to_string()
    } else if near(1.0) {
        "1 m".to_string()
    } else if near(0.0254) {
        "1 inch".to_string()
    } else if near(0.001) {
        "1 mm".to_string()
    } else {
        format!("{meters} m")
    }
}

/// An FBX file chosen in the system's dialog.
fn choose_fbx() -> Option<String> {
    rfd::FileDialog::new()
        .set_title("Import model")
        .add_filter("FBX model", &["fbx"])
        .pick_file()
        .map(|path| path.display().to_string())
}

/// The viewer's facts for `dump`.
fn publish(view: Res<ModelView>, mut dump: ResMut<console::DumpFacts>) {
    if dump.wanted() {
        dump.0.insert("model_view".into(), facts(&view));
    }
}

/// What the viewer shows: each model with where it stands, its size, its
/// counts and its textures, the layout, the message and the camera.
fn facts(view: &ModelView) -> serde_json::Value {
    let part = |at: usize, part: &Part| {
        let model = &part.facts;
        let file = match &part.from {
            From::Game(_) => serde_json::Value::Null,
            From::File { source, materials } => serde_json::json!({
                "creator": source.creator,
                "unit_meters": source.unit_meters,
                "up": source.up,
                "notes": source.notes,
                "materials": materials.iter().map(|material| serde_json::json!({
                    "name": material.name,
                    "drawn": material.drawn,
                    "maps": material.maps.iter()
                        .map(|(property, file)| serde_json::json!({"property": property, "file": file}))
                        .collect::<Vec<_>>(),
                })).collect::<Vec<_>>(),
            }),
        };
        serde_json::json!({
            "game": part.key(),
            "name": part.name,
            "level": part.level,
            "hung_on": view.hung_body(at).map(|body| view.parts[body].name.clone()),
            "project": part.project.as_ref().map(|project| serde_json::json!({
                "name": project.name,
                "folder": project.folder,
                "keep_joints": project.keep_joints,
                "fit_neck": project.fit_neck,
            })),
            "export": part.project.as_ref().map(|project| serde_json::json!({
                "model": project.export.model,
                "texture": project.export.texture,
                "size": project.export.size,
                "shine": project.export.shine,
                "also": project.export.also,
                "supermodel": project.export.supermodel,
            })),
            "hooks": part.hooks.iter().map(|(name, point)| serde_json::json!({
                "name": name,
                "point": part.shown_hook(*point).to_array(),
            })).collect::<Vec<_>>(),
            "adjust": {
                "scale": part.adjust.scale,
                "turn": part.adjust.turn.to_array(),
                "origin": part.adjust.origin.to_array(),
            },
            "file": file,
            "at": view.shift(at).to_array(),
            "size": model.size().to_array(),
            "min": model.min.to_array(),
            "max": model.max.to_array(),
            "triangles": model.triangles,
            "vertices": model.vertices,
            "meshes": model.meshes,
            "textures": model.textures,
            "missing": model.missing,
        })
    };
    let orbit = &view.orbit;
    serde_json::json!({
            "models": view.parts.iter().enumerate().map(|(at, p)| part(at, p)).collect::<Vec<_>>(),
            "layout": view.layout.key(),
            "picking": view.picking.as_ref().map(Picked::words),
            "gizmo": { "tool": GizmoTool::word(view.gizmo_tool), "snap": view.snapping },
            "undo": view.undo.len(),
            "unsaved": view.unsaved,
            "mesh": {
                "wireframe": view.show_wireframe,
                "editing": view.editing,
                "selected": view.selection.len(),
                "soft": view.soft_radius,
                "edited": view.mesh_edited,
                "middle": view.selection_middle().map(|middle| middle.to_array()),
            },
            "exporting": view.exporting.is_some(),
            "clip": {
                "name": view.clip,
                "playing": view.clip_playing,
                "at": view.clip_time,
                "length": view.motion_length(),
                "clips": view.first_clips().iter()
                    .map(|clip| serde_json::json!({"name": clip.name, "length": clip.length}))
                    .collect::<Vec<_>>(),
            },
            "rig": {
                "running": view.rigging.is_some(),
                "game": view.rig_game.key(),
                "body": view.rig_typed,
            },
            "blender": {
                "program": view.blender().map(|path| path.display().to_string()),
                "watching": view.watch.as_ref().map(|watch| watch.file.display().to_string()),
                "changed": view.watch.as_ref().is_some_and(|watch| watch.changed),
                "started": view.blender_started,
            },
            "grips": view.compared_origins().iter()
                .map(|(name, at)| serde_json::json!({"name": name, "at": at.to_array()}))
                .collect::<Vec<_>>(),
            "hold": view.hold.map(|(grip, stance)| serde_json::json!({
                "grip": grip_word(grip),
                "stance": stance_word(stance),
                "body": if view.posed.is_empty() { held_pose::BODY.0 } else { "shown" },
                "gun": (!view.posed.is_empty()).then(|| gun_name(grip)),
                "posed": view.posed.iter().filter(|posed| posed.is_some()).count(),
                "hand": view.held.as_ref().map(|(_, hand)| hand.w_axis.truncate().to_array()),
            })),
            "bones": {
                "shown": view.show_bones,
                "models": view.bones.iter().map(|bones| {
                    let fits = if bones.first { view.shown_fits() } else { Vec::new() };
                    let joints = bones.joints(&fits);
                    serde_json::json!({
                        "model": bones.model,
                        "first": bones.first,
                        "joints": joints.iter().map(|joint| serde_json::json!({
                            "name": joint.name,
                            "at": joint.at.to_array(),
                            "parent": joint.parent.map(|parent| joints[parent].name.clone()),
                        })).collect::<Vec<_>>(),
                    })
                }).collect::<Vec<_>>(),
                "joint": view.joint,
                "fits": (view.parts.first())
                    .and_then(|part| part.project.as_ref())
                    .map_or_else(Vec::new, |project| project.fits.iter().map(|fit| serde_json::json!({
                        "joint": fit.joint,
                        "turn": fit.turn,
                        "offset": fit.offset,
                        "scale": fit.scale,
                    })).collect::<Vec<_>>()),
            },
            "shown": { "min": view.shown.min.to_array(), "max": view.shown.max.to_array() },
            "message": view.message,
            "catalog": view.catalog.models.iter()
                .map(|(game, models)| (game.key().to_string(), models.len().into()))
                .collect::<serde_json::Map<String, serde_json::Value>>(),
            "textures": view.catalog.textures.iter()
                .map(|(game, names)| (game.key().to_string(), names.len().into()))
                .collect::<serde_json::Map<String, serde_json::Value>>(),
            "orbit": {
                "target": orbit.target.to_array(),
                "yaw": orbit.yaw.to_degrees(),
                "pitch": orbit.pitch.to_degrees(),
                "distance": orbit.distance,
            },
    })
}
