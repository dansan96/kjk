//! The model viewer (`kjk-level-editor --models GAME MODEL`): one model of
//! KOTOR 1, KOTOR 2 or Jedi Academy, drawn alone above a grid in meters,
//! with its size, its triangles and its textures in a panel beside it. The
//! picker's Models tab starts it (`picker`).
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

use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};
use kjk_game::scene::{FlyCamera, FlyControls, game_to_bevy, placement, to_mat4};
use kjk_game::viewer::{LoadedScene, Placed};
use vfs::Game;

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

/// The viewer's state.
#[derive(Resource)]
pub struct ModelView {
    game: Game,
    name: String,
    /// For a KOTOR model that only a level's own archives hold: that level.
    level: Option<String>,
    facts: Facts,
    orbit: Orbit,
    /// Whether the pointer is over a panel, or a panel has the keys.
    pointer_on_panel: bool,
    keys_on_panel: bool,
    fonts_set: bool,
}

/// `name` of `game` read into a scene of its own. `level` names the
/// KOTOR level whose archives hold the model, for a model of one level
/// only.
pub fn open(
    game: &str,
    name: &str,
    level: Option<&str>,
) -> Result<(ModelView, LoadedScene), String> {
    let game =
        Game::from_key(&game.to_ascii_lowercase()).ok_or(format!("{game} is not k1, tsl or ja"))?;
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
    let facts = Facts::of(&scene);
    let view = ModelView {
        game,
        name: name.to_string(),
        level: level.map(str::to_string),
        orbit: facts.framing(),
        facts,
        pointer_on_panel: false,
        keys_on_panel: false,
        fonts_set: false,
    };
    Ok((view, scene))
}

/// Adds the viewer to the game's app.
pub fn install(app: &mut App, view: ModelView) {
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
        .add_systems(Startup, (crate::ui::egui_writes_gamma, grid))
        .add_systems(
            Update,
            (crate::ui::attach_egui, commands, orbit, place_camera).chain(),
        )
        .add_systems(EguiPrimaryContextPass, window)
        .add_systems(Update, publish);
}

/// The grid on the ground (Z = 0), with a line every meter, a line every
/// 10 centimeters for a small model, and the X, Y and Z axes from the
/// model's origin in red, green and blue. It reaches a meter past the
/// model on every side.
fn grid(
    view: Res<ModelView>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let facts = &view.facts;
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
        view.orbit = view.facts.framing();
    }
    if view.pointer_on_panel {
        return;
    }
    let orbit = &mut view.orbit;
    let delta = motion.delta;
    if buttons.pressed(MouseButton::Left) {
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

fn place_camera(view: Res<ModelView>, mut cameras: Query<&mut Transform, With<FlyCamera>>) {
    let transform = view.orbit.transform();
    for mut camera in &mut cameras {
        *camera = transform;
    }
}

/// `edit frame` frames the model again. `edit orbit YAW PITCH [DISTANCE]`
/// places the camera: its turn around the model from the +X axis and its
/// height angle in degrees, and its distance in meters.
fn commands(mut view: ResMut<ModelView>, mut requests: ResMut<console::EditRequests>) {
    for words in std::mem::take(&mut requests.0) {
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let number = |word: &str| word.parse::<f32>().ok().filter(|value| value.is_finite());
        match words.as_slice() {
            ["frame"] => view.orbit = view.facts.framing(),
            ["orbit", yaw, pitch, rest @ ..] => {
                let distance = rest.first().map(|word| number(word));
                match (number(yaw), number(pitch), distance) {
                    (Some(yaw), Some(pitch), None | Some(Some(_))) => {
                        let orbit = &mut view.orbit;
                        orbit.yaw = yaw.to_radians();
                        orbit.pitch = pitch.to_radians().clamp(-STEEPEST, STEEPEST);
                        if let Some(Some(distance)) = distance {
                            orbit.distance = distance.clamp(NEAREST, FURTHEST);
                        }
                    }
                    _ => warn!(target: "editor", "edit {}: not numbers", words.join(" ")),
                }
            }
            _ => warn!(target: "editor", "edit {}: not a model viewer command", words.join(" ")),
        }
    }
}

fn game_label(game: Game) -> &'static str {
    match game {
        Game::Kotor1 => "KOTOR 1",
        Game::Kotor2 => "KOTOR 2",
        Game::JediAcademy => "Jedi Academy",
    }
}

fn window(mut contexts: EguiContexts, mut view: ResMut<ModelView>) {
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let ctx = ctx.clone();
    let view = &mut *view;
    if !view.fonts_set {
        view.fonts_set = true;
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
    egui::Panel::right("model")
        .resizable(true)
        .default_size(300.0)
        .show(&mut root, |ui| {
            let facts = &view.facts;
            ui.heading(&view.name);
            let from = match &view.level {
                Some(level) => format!("{}, level {level}", game_label(view.game)),
                None => game_label(view.game).to_string(),
            };
            ui.label(egui::RichText::new(from).weak());
            ui.separator();
            let size = facts.size();
            egui::Grid::new("model facts")
                .num_columns(2)
                .striped(true)
                .show(ui, |ui| {
                    for (label, value) in [
                        ("Width (X)", format!("{:.3} m", size.x)),
                        ("Depth (Y)", format!("{:.3} m", size.y)),
                        ("Height (Z)", format!("{:.3} m", size.z)),
                        ("Triangles", facts.triangles.to_string()),
                        ("Vertices", facts.vertices.to_string()),
                        ("Meshes", facts.meshes.to_string()),
                    ] {
                        ui.label(label);
                        ui.label(value);
                        ui.end_row();
                    }
                });
            ui.separator();
            ui.label(format!("Textures ({})", facts.textures.len()));
            egui::ScrollArea::vertical()
                .max_height(200.0)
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
            ui.separator();
            let fine = size.max_element() < FINE_GRID_BELOW;
            ui.label(
                egui::RichText::new(if fine {
                    "Grid lines are 1 m and 10 cm apart."
                } else {
                    "Grid lines are 1 m apart."
                })
                .weak(),
            );
            ui.label(
                egui::RichText::new(
                    "Drag to orbit. Right-drag to pan. Scroll to zoom. Press F to frame the model.",
                )
                .weak(),
            );
        });
    view.pointer_on_panel = ctx.egui_wants_pointer_input() || ctx.is_pointer_over_egui();
    view.keys_on_panel = ctx.egui_wants_keyboard_input();
}

/// The viewer's facts for `dump`.
fn publish(view: Res<ModelView>, mut facts: ResMut<console::DumpFacts>) {
    if !facts.wanted() {
        return;
    }
    let model = &view.facts;
    let orbit = &view.orbit;
    facts.0.insert(
        "model_view".into(),
        serde_json::json!({
            "game": view.game.key(),
            "name": view.name,
            "level": view.level,
            "size": model.size().to_array(),
            "min": model.min.to_array(),
            "max": model.max.to_array(),
            "triangles": model.triangles,
            "vertices": model.vertices,
            "meshes": model.meshes,
            "textures": model.textures,
            "missing": model.missing,
            "orbit": {
                "target": orbit.target.to_array(),
                "yaw": orbit.yaw.to_degrees(),
                "pitch": orbit.pitch.to_degrees(),
                "distance": orbit.distance,
            },
        }),
    );
}
