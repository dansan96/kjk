//! What `kjk-level-editor` shows when it is started with no module: the
//! projects made so far, and every module of each KOTOR game installed,
//! with its entry area's name, to pick one to edit. When Jedi Academy is
//! installed, its levels are listed too, to cut into rooms (`ja_rooms`).
//! A project that keeps a Jedi Academy level's rooms is listed with that
//! level, beside its KOTOR level if it has one. The Models tab lists each
//! game's models instead, sorted by kind (`model_list`).
//!
//! A project is opened once in a process, before any install is read
//! (`level_edit::active`), so the picker does not load the level itself. It
//! starts the editor again, as a program of its own, on what was picked,
//! and closes.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{Receiver, channel};

use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};
use fmt_odyssey::ResType;
use vfs::Game;

use kjk_game::scene::FlyControls;

use crate::model_list::{self, Kind, Listed};

/// A module the picker lists.
struct Module {
    resref: String,
    /// Its entry area's name, once read (`names`); `None` until then, and
    /// for one that has none.
    name: Option<String>,
}

/// A project found in the projects' folder.
#[derive(Debug, Clone)]
pub(crate) struct Found {
    pub(crate) name: String,
    pub(crate) game: String,
    pub(crate) module: String,
    /// When its folder last changed, for the newest first.
    changed: Option<std::time::SystemTime>,
}

/// What the thread that reads the installs sends.
enum Read {
    /// A module's name: its game, its resref and its name.
    Name(Game, String, String),
    /// Models of a game to add to its list.
    Models(Game, Vec<Listed>),
    /// A game's models are all read.
    ModelsDone(Game),
}

/// A game's models, for the Models tab.
#[derive(Default)]
struct Models {
    listed: Vec<Listed>,
    /// Whether the thread has read them all.
    done: bool,
}

/// The picker's state.
#[derive(Resource)]
struct Picker {
    /// Each KOTOR game installed, with its modules.
    games: Vec<(Game, Vec<Module>)>,
    tab: usize,
    projects: Vec<Found>,
    /// The model projects (`model_edit::project`), the newest first.
    model_projects: Vec<model_edit::project::ModelProject>,
    /// The modules' names and the models as the thread reads them.
    names: std::sync::Mutex<Receiver<Read>>,
    search: String,
    /// Whether the central panel lists models instead of levels.
    showing_models: bool,
    /// Each game's models.
    models: BTreeMap<&'static str, Models>,
    /// The kind of model listed; `None` lists every kind.
    kind: Option<Kind>,
    /// The model selected in the Models tab: its game and name.
    model: Option<(Game, String)>,
    /// Whether to open the selected model in the viewer this frame.
    view_model: bool,
    /// An FBX file chosen to open in the viewer this frame.
    importing: Option<String>,
    /// The module picked: its game and resref.
    picked: Option<(Game, String)>,
    project: String,
    /// The name of a new map to make from the picked level.
    new_map: String,
    message: Option<String>,
    headless: bool,
    fonts_set: bool,
    /// The agent link, while it is on (`agent::WindowLink`).
    link: Option<crate::agent::WindowLink>,
}

/// Adds the picker to the game's app.
pub fn install(app: &mut App, headless: bool) {
    let discovery = kjk_game::discover();
    let mut games = Vec::new();
    let mut indexes = Vec::new();
    for game in [Game::Kotor1, Game::Kotor2] {
        let Some(install) = discovery.get(game) else {
            continue;
        };
        let Ok(index) = vfs::DirIndex::of_install(install) else {
            continue;
        };
        let modules = vfs::resolver::Resolver::modules(&index)
            .into_iter()
            .map(|resref| Module { resref, name: None })
            .collect();
        games.push((game, modules));
        indexes.push((game, index));
    }
    let mut models = BTreeMap::new();
    // Jedi Academy's levels, to cut into rooms. A level is named as the
    // game names it: its path without `maps/` and `.bsp`.
    if let Ok(stack) = kjk_game::viewer_ja::stack(&discovery) {
        let files = kjk_game::viewer_ja::Files::new(&stack);
        let mut levels: Vec<Module> = (files.names())
            .filter_map(|name| name.strip_prefix("maps/")?.strip_suffix(".bsp"))
            .map(|level| Module {
                resref: level.to_string(),
                name: None,
            })
            .collect();
        levels.sort_by(|a, b| a.resref.cmp(&b.resref));
        if !levels.is_empty() {
            games.push((Game::JediAcademy, levels));
        }
        let listed = model_list::ja(files.names());
        models.insert(Game::JediAcademy.key(), Models { listed, done: true });
    }
    let (send, names) = channel();
    std::thread::Builder::new()
        .name("module names".into())
        .spawn(move || {
            for (game, index) in indexes {
                if read_names(game, &index, &send).is_none() {
                    return;
                }
            }
        })
        .expect("the names' thread starts");
    app.insert_resource(Picker {
        games,
        tab: 0,
        projects: projects(),
        model_projects: model_projects(),
        names: std::sync::Mutex::new(names),
        search: String::new(),
        showing_models: false,
        models,
        kind: None,
        model: None,
        view_model: false,
        importing: None,
        link: crate::agent::WindowLink::from_env(headless),
        picked: None,
        project: String::new(),
        new_map: String::new(),
        message: None,
        headless,
        fonts_set: false,
    })
    .insert_resource(kjk_game::rolloff::LightingMode::Enhanced)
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
    .add_systems(Update, (crate::ui::attach_egui, take_names, commands))
    .add_systems(EguiPrimaryContextPass, window)
    .add_systems(Update, (publish, link))
    .add_systems(Last, take_shot);
}

/// Each module's entry area's name (its ARE's `Name`), else the module's
/// own (its IFO's `Mod_Name`), sent as it is read. The game's models are
/// sent too: the shared data's first, then each module's own. `None` once
/// the picker has closed.
fn read_names(
    game: Game,
    index: &vfs::DirIndex,
    send: &std::sync::mpsc::Sender<Read>,
) -> Option<()> {
    let Ok(base) = vfs::resolver::Resolver::base(game, index, vfs::resolver::TextureQuality::High)
    else {
        return send.send(Read::ModelsDone(game)).ok();
    };
    let shared = model_list::kotor_shared(&base);
    let mut listed: BTreeSet<String> = shared.iter().map(|model| model.name.clone()).collect();
    send.send(Read::Models(game, shared)).ok()?;
    let talk = base.talk.get();
    let text = |loc: Option<&fmt_odyssey::gff::LocString>| -> Option<String> {
        let loc = loc?;
        if let Some((_, own)) = loc.strings.first()
            && !own.is_empty()
        {
            return Some(level_edit::game_text(own));
        }
        let line = talk.as_ref()?.text(loc.strref)?;
        (!line.is_empty()).then(|| level_edit::game_text(line))
    };
    for resref in vfs::resolver::Resolver::modules(index) {
        let Ok(resolver) = base.with_module(index, &resref) else {
            continue;
        };
        let own = model_list::kotor_module(&resolver, &resref, &listed);
        listed.extend(own.iter().map(|model| model.name.clone()));
        send.send(Read::Models(game, own)).ok()?;
        let Some(ifo) = resolver
            .read("module", ResType::IFO)
            .and_then(|bytes| fmt_odyssey::gff::Gff::parse(&bytes).ok())
        else {
            continue;
        };
        let area = ifo.root.resref("Mod_Entry_Area").and_then(|area| {
            let bytes = resolver.read(&area, ResType::ARE)?;
            let are = fmt_odyssey::gff::Gff::parse(&bytes).ok()?;
            text(are.root.locstring("Name"))
        });
        let name = area.or_else(|| text(ifo.root.locstring("Mod_Name")));
        if let Some(name) = name {
            send.send(Read::Name(game, resref, name.trim().to_string()))
                .ok()?;
        }
    }
    send.send(Read::ModelsDone(game)).ok()
}

/// The Jedi Academy levels the projects keep rooms of
/// (`level_edit::ja_rooms`), each as a project of the game `ja`.
fn ja_projects(folder: &std::path::Path) -> Vec<Found> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .flat_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            (level_edit::ja_rooms::kept(&entry.path()).into_iter()).map(move |(level, changed)| {
                Found {
                    name: name.clone(),
                    game: Game::JediAcademy.key().to_string(),
                    module: level_edit::ja_rooms::short(&level).to_string(),
                    changed,
                }
            })
        })
        .collect()
}

/// The projects in the projects' folder, the newest first.
pub(crate) fn projects() -> Vec<Found> {
    let Some(folder) = level_edit::projects_folder(|var| std::env::var(var).ok()) else {
        return Vec::new();
    };
    let mut found: Vec<Found> = std::fs::read_dir(&folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let project = level_edit::Project::open(&path).ok()?;
            let changed = std::fs::metadata(path.join(level_edit::project::PROJECT_FILE))
                .and_then(|meta| meta.modified())
                .ok();
            let changed = [
                level_edit::project::AREA_FILE,
                &format!("{}.git", project.area),
            ]
            .iter()
            .filter_map(|file| {
                std::fs::metadata(path.join(file))
                    .and_then(|m| m.modified())
                    .ok()
            })
            .chain(changed)
            .max();
            Some(Found {
                name: project.name,
                game: project.game,
                module: project.module,
                changed,
            })
        })
        .collect();
    found.extend(ja_projects(&folder));
    found.sort_by(|a, b| b.changed.cmp(&a.changed).then(a.name.cmp(&b.name)));
    found
}

fn take_names(mut picker: ResMut<Picker>) {
    let picker = &mut *picker;
    let read: Vec<Read> = match picker.names.lock() {
        Ok(receiver) => receiver.try_iter().collect(),
        Err(_) => Vec::new(),
    };
    for read in read {
        match read {
            Read::Name(game, resref, name) => {
                if let Some((_, modules)) = picker.games.iter_mut().find(|(g, _)| *g == game)
                    && let Some(module) = modules.iter_mut().find(|m| m.resref == resref)
                {
                    module.name = Some(name);
                }
            }
            Read::Models(game, more) => {
                // A model listed already takes the later one's kind: a room
                // of the shared data is known as a room once a level's
                // layout places it.
                let models = picker.models.entry(game.key()).or_default();
                for model in more {
                    match (models.listed).binary_search_by(|listed| listed.name.cmp(&model.name)) {
                        Ok(at) => models.listed[at].kind = model.kind,
                        Err(at) => models.listed.insert(at, model),
                    }
                }
            }
            Read::ModelsDone(game) => picker.models.entry(game.key()).or_default().done = true,
        }
    }
}

/// The editor started on `game`'s `module`, in project `project`, and the
/// picker closed; with `base`, on a new map named `module` whose area
/// starts from `base`'s. A Jedi Academy level is started in the rooms tool.
/// Any project keeps its rooms, whatever game the project edits. A
/// headless picker (a check) names what it would start.
fn open(
    picker: &Picker,
    exit: &mut MessageWriter<AppExit>,
    (game, module, project): (Game, &str, &str),
    base: Option<&str>,
) -> Result<Option<String>, String> {
    if base.is_some() && game == Game::JediAcademy {
        return Err("Select a KOTOR 1 or KOTOR 2 level as the base for a new map.".to_string());
    }
    if base.is_some()
        && let Some(problem) = level_edit::map::name_problem(module)
    {
        return Err(format!("{problem}."));
    }
    let folder = level_edit::folder_of(project, |var| std::env::var(var).ok())?;
    // A project of another game cannot take the level. Any other project
    // takes a level of its game beside the ones it has (`main::setup`).
    if game != Game::JediAcademy
        && let Ok(found) = level_edit::Project::open(&folder)
        && found.game != game.key()
    {
        return Err(format!(
            "Project \"{project}\" already uses {} {}. Choose another name.",
            found.game, found.module
        ));
    }
    // The names as `child::project_arg` says they are given.
    let mut args = vec![crate::child::project_arg(project)];
    args.extend(base.map(|base| format!("--new-map={base}")));
    args.extend(["--", game.key(), module].map(str::to_string));
    start(picker, exit, args, "editor")
}

/// This program started again with `args`, and the picker closed. The
/// agent link stays on in the program started when it is on here. A
/// headless picker (a check) only names what it would start.
fn start(
    picker: &Picker,
    exit: &mut MessageWriter<AppExit>,
    args: Vec<String>,
    what: &str,
) -> Result<Option<String>, String> {
    if picker.headless {
        let message = format!("would start kjk-level-editor {}", args.join(" "));
        info!(target: "editor", "{message}");
        return Ok(Some(message));
    }
    let me = std::env::current_exe().map_err(|error| error.to_string());
    let started = me.and_then(|me| {
        let mut start = std::process::Command::new(me);
        start.args(args);
        match crate::agent::carried(picker.link.is_some()) {
            Some(name) => start.env(crate::agent::VAR, name),
            None => start.env_remove(crate::agent::VAR),
        };
        start.spawn().map_err(|error| error.to_string())
    });
    match started {
        Ok(_) => {
            exit.write(AppExit::Success);
            Ok(None)
        }
        Err(why) => Err(format!("Failed to launch {what}: {why}")),
    }
}

/// What a command answered, said in the picker's message line.
fn say(picker: &mut Picker, answer: Result<Option<String>, String>) {
    match answer {
        Ok(Some(message)) | Err(message) => picker.message = Some(message),
        Ok(None) => {}
    }
}

/// The model projects in their folder, the newest first.
fn model_projects() -> Vec<model_edit::project::ModelProject> {
    model_edit::project::root(|var| std::env::var(var).ok())
        .map(|root| model_edit::project::list(&root))
        .unwrap_or_else(Vec::new)
}

/// The viewer started on the model project `name` (`model_view`), and the
/// picker closed. A headless picker (a check) names what it would start.
fn open_model_project(
    picker: &Picker,
    exit: &mut MessageWriter<AppExit>,
    name: &str,
) -> Result<Option<String>, String> {
    if !picker
        .model_projects
        .iter()
        .any(|project| project.name == name)
    {
        return Err(format!("No model project is named {name}."));
    }
    let args = ["--models", "--", "project", name]
        .map(str::to_string)
        .to_vec();
    start(picker, exit, args, "viewer")
}

/// `edit open GAME MODULE [PROJECT]`, `edit search TEXT`, `edit tab GAME`,
/// `edit models`, `edit levels`, `edit kind KIND`, `edit model NAME` (in
/// the tab's game), `edit view` (the selected model), `edit import PATH`
/// (an FBX file) and `edit model-project NAME`, for checks.
fn commands(
    mut picker: ResMut<Picker>,
    mut requests: ResMut<console::EditRequests>,
    mut exit: MessageWriter<AppExit>,
) {
    for words in std::mem::take(&mut requests.0) {
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let answer = command(&mut picker, &mut exit, &words, None);
        say(&mut picker, answer);
    }
}

/// One of the picker's commands. The agent link's own (`list`) need its
/// `folder`. The answer is `Ok` with anything to say, or the reason.
fn command(
    picker: &mut Picker,
    exit: &mut MessageWriter<AppExit>,
    words: &[&str],
    folder: Option<&std::path::Path>,
) -> Result<Option<String>, String> {
    let game_of = |key: &str| Game::from_key(key).ok_or(format!("{key} is not k1, tsl or ja"));
    match words {
        ["open", game, module, rest @ ..] => {
            let game = game_of(game)?;
            let project =
                (rest.first()).map_or_else(|| project_for(module), |name| name.to_string());
            open(picker, exit, (game, module, &project), None)
        }
        ["new", game, base, name] => open(picker, exit, (game_of(game)?, name, name), Some(base)),
        ["search", rest @ ..] => {
            picker.search = rest.join(" ");
            Ok(None)
        }
        ["models"] => {
            picker.showing_models = true;
            Ok(None)
        }
        ["levels"] => {
            picker.showing_models = false;
            Ok(None)
        }
        ["kind", "all"] => {
            picker.kind = None;
            Ok(None)
        }
        ["kind", kind] => {
            picker.kind =
                Some(Kind::from_key(kind).ok_or(format!("{kind} is not a kind of model"))?);
            Ok(None)
        }
        ["tab", tab] => {
            let at = (picker.games.iter())
                .position(|(game, _)| game.key() == *tab)
                .ok_or(format!("{tab} is not installed"))?;
            picker.tab = at;
            Ok(None)
        }
        ["model", name] => {
            let (game, _) = picker.games.get(picker.tab).ok_or("no game is installed")?;
            picker.model = Some((*game, name.to_string()));
            Ok(None)
        }
        ["view"] => view_model(picker, exit),
        ["import", rest @ ..] if !rest.is_empty() => import_model(picker, exit, &rest.join(" ")),
        ["model-project", name] => open_model_project(picker, exit, name),
        // Every model of a game, or of the tab's game, as the Models tab
        // lists them.
        ["list", rest @ ..] => {
            let folder = folder.ok_or("list writes into the agent link's folder")?;
            let game = match rest {
                [] => picker
                    .games
                    .get(picker.tab)
                    .map(|(game, _)| *game)
                    .ok_or("no game is installed")?,
                [game] => game_of(game)?,
                _ => return Err("list takes a game: k1, tsl or ja".to_string()),
            };
            let empty = Models::default();
            let models = picker.models.get(game.key()).unwrap_or(&empty);
            let listed: Vec<serde_json::Value> = (models.listed.iter())
                .map(|model| {
                    serde_json::json!({
                        "name": model.name,
                        "kind": model.kind.key(),
                        "level": model.module,
                        "from_mod": model.from_mod,
                    })
                })
                .collect();
            let count = listed.len();
            let file =
                serde_json::json!({ "game": game.key(), "done": models.done, "models": listed });
            crate::agent::write_json_in(folder, "models.json", &file)?;
            Ok(Some(if models.done {
                format!("{count} models listed in models.json")
            } else {
                format!(
                    "{count} models listed in models.json so far; the rest are still being read"
                )
            }))
        }
        _ => Err(format!("edit {}: not a picker command", words.join(" "))),
    }
}

/// The project's name a level starts with: the level's own, a folder in
/// it joined by `-` (`mp/ffa3` is `mp-ffa3`), since a project's name is a
/// folder's name.
fn project_for(level: &str) -> String {
    level.replace('/', "-")
}

fn game_label(game: Game) -> &'static str {
    match game {
        Game::Kotor1 => "KOTOR 1",
        Game::Kotor2 => "KOTOR 2",
        Game::JediAcademy => "Jedi Academy",
    }
}

fn window(
    mut contexts: EguiContexts,
    mut picker: ResMut<Picker>,
    mut exit: MessageWriter<AppExit>,
) {
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let ctx = ctx.clone();
    let picker = &mut *picker;
    if !picker.fonts_set {
        picker.fonts_set = true;
        if let Ok(fonts) = ::fonts::system() {
            crate::ui::use_fonts(&ctx, fonts);
        }
    }
    let mut root = egui::Ui::new(
        ctx.clone(),
        "picker".into(),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );
    let mut opening: Option<(Game, String, String)> = None;
    // A new map to make: its game, the level it starts from and its name.
    let mut making: Option<(Game, String, String)> = None;
    // A model project clicked in the left panel, to open in the viewer.
    let mut opening_model: Option<String> = None;
    egui::Panel::left("projects")
        .resizable(true)
        .default_size(320.0)
        .show(&mut root, |ui| {
            if picker.showing_models {
                if let Some(name) = model_project_list(ui, picker) {
                    opening_model = Some(name);
                }
                return;
            }
            ui.heading("Projects");
            if picker.projects.is_empty() {
                ui.label("No projects yet. Select a level on the right to create one.");
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                for project in &picker.projects {
                    let game = Game::from_key(&project.game);
                    // The level's name, once the thread has read it.
                    let level = picker
                        .games
                        .iter()
                        .find(|(g, _)| Some(*g) == game)
                        .and_then(|(_, modules)| {
                            modules.iter().find(|m| m.resref == project.module)
                        })
                        .and_then(|m| m.name.clone());
                    let under = format!(
                        "{}   {}{}",
                        game.map_or(project.game.clone(), |game| game_label(game).to_string()),
                        level.map_or(String::new(), |name| format!("{name}, ")),
                        project.module
                    );
                    let mut text = egui::text::LayoutJob::default();
                    text.append(
                        &project.name,
                        0.0,
                        egui::TextFormat {
                            font_id: egui::FontId::proportional(15.0),
                            color: ui.visuals().strong_text_color(),
                            ..Default::default()
                        },
                    );
                    text.append(
                        &format!("\n{under}"),
                        0.0,
                        egui::TextFormat {
                            font_id: egui::FontId::proportional(12.0),
                            color: ui.visuals().weak_text_color(),
                            ..Default::default()
                        },
                    );
                    let row = ui.add(
                        egui::Button::new(text)
                            .wrap_mode(egui::TextWrapMode::Wrap)
                            .min_size(egui::vec2(ui.available_width(), 0.0)),
                    );
                    if row.clicked()
                        && let Some(game) = game
                    {
                        opening = Some((game, project.module.clone(), project.name.clone()));
                    }
                }
            });
        });
    egui::Panel::bottom("open").show(&mut root, |ui| {
        if picker.showing_models {
            model_bar(ui, picker);
            return;
        }
        ui.horizontal(|ui| {
            match &picker.picked {
                Some((game, module)) => {
                    ui.label(format!("{} {module}", game_label(*game)));
                }
                None => {
                    ui.label("No level selected");
                }
            }
            ui.separator();
            ui.label("Project");
            ui.add(egui::TextEdit::singleline(&mut picker.project).desired_width(200.0));
            let ready = picker.picked.is_some() && level_edit::valid_name(&picker.project);
            if ui.add_enabled(ready, egui::Button::new("Open")).clicked()
                && let Some((game, module)) = picker.picked.clone()
            {
                opening = Some((game, module, picker.project.clone()));
            }
            if let Some(message) = &picker.message {
                ui.separator();
                ui.label(message);
            }
        });
        ui.horizontal(|ui| {
            ui.label("New map");
            ui.add(
                egui::TextEdit::singleline(&mut picker.new_map)
                    .hint_text("my_map")
                    .desired_width(140.0),
            );
            let kotor =
                (picker.picked.as_ref()).is_some_and(|(game, _)| *game != Game::JediAcademy);
            let problem = level_edit::map::name_problem(&picker.new_map);
            let ready = kotor && problem.is_none();
            // Why Create cannot be pressed yet, said beside it.
            let why = if !kotor {
                Some(
                    "Select a KOTOR 1 or 2 level first (used for initial lighting, fog, and audio)."
                        .to_string(),
                )
            } else if picker.new_map.is_empty() {
                None
            } else {
                problem.map(|problem| format!("Invalid name: {problem}."))
            };
            let make = ui
                .add_enabled(ready, egui::Button::new("Create"))
                .on_hover_text(
                    "Create a new map from game rooms, inheriting lighting, fog, and audio from \
                     the selected level.",
                )
                .on_disabled_hover_text(
                    why.clone()
                        .unwrap_or_else(|| "Enter a map name (1–12 chars: a–z, 0–9, _).".into()),
                );
            if let Some(why) = &why {
                ui.label(
                    egui::RichText::new(why)
                        .small()
                        .color(ui.visuals().warn_fg_color),
                );
            }
            if make.clicked()
                && let Some((game, module)) = picker.picked.clone()
            {
                let name = picker.new_map.clone();
                making = Some((game, module, name));
            }
            ui.label(
                egui::RichText::new("1–12 chars: a–z, 0–9, _")
                    .small()
                    .weak(),
            );
        });
    });
    egui::CentralPanel::default().show(&mut root, |ui| {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut picker.showing_models, false, "Levels");
            ui.selectable_value(&mut picker.showing_models, true, "Models");
            ui.separator();
            for at in 0..picker.games.len() {
                let label = game_label(picker.games[at].0);
                ui.selectable_value(&mut picker.tab, at, label);
            }
            ui.separator();
            let hint = if picker.showing_models {
                "Search models"
            } else {
                "Search names and modules"
            };
            ui.add(
                egui::TextEdit::singleline(&mut picker.search)
                    .hint_text(hint)
                    .desired_width(260.0),
            );
            ui.separator();
            let mut on = picker.link.is_some();
            if ui
                .checkbox(&mut on, "Agent link")
                .on_hover_text(
                    "Let an agent on this computer read the picker and send it commands.",
                )
                .changed()
            {
                picker.link = if on {
                    match crate::agent::WindowLink::open(picker.headless) {
                        Ok(link) => Some(link),
                        Err(why) => {
                            picker.message = Some(format!("Failed to start agent link: {why}"));
                            None
                        }
                    }
                } else {
                    None
                };
            }
        });
        let Some((game, modules)) = picker.games.get(picker.tab) else {
            ui.label("No supported games found (KOTOR 1, KOTOR 2, or Jedi Academy).");
            return;
        };
        if picker.showing_models {
            let game = *game;
            model_list(ui, picker, game);
            return;
        }
        let game = *game;
        let search = picker.search.to_ascii_lowercase();
        let rows: Vec<(&str, &str)> = modules
            .iter()
            .map(|m| (m.resref.as_str(), m.name.as_deref().unwrap_or("")))
            .filter(|(resref, name)| {
                search.is_empty()
                    || resref.contains(&search)
                    || name.to_ascii_lowercase().contains(&search)
            })
            .collect();
        let mut clicked: Option<(String, bool)> = None;
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(
            ui,
            22.0,
            rows.len(),
            |ui, range| {
                for (resref, name) in &rows[range] {
                    let picked = picker.picked.as_ref() == Some(&(game, resref.to_string()));
                    let label = if name.is_empty() {
                        resref.to_string()
                    } else {
                        format!("{name}   ({resref})")
                    };
                    let row = ui.selectable_label(picked, label);
                    if row.clicked() {
                        clicked = Some((resref.to_string(), false));
                    }
                    if row.double_clicked() {
                        clicked = Some((resref.to_string(), true));
                    }
                }
            },
        );
        if let Some((resref, now)) = clicked {
            picker.project = project_for(&resref);
            picker.picked = Some((game, resref.clone()));
            if now {
                opening = Some((game, resref.clone(), project_for(&resref)));
            }
        }
    });
    if picker.view_model {
        let answer = view_model(picker, &mut exit);
        say(picker, answer);
    }
    if let Some(name) = opening_model {
        let answer = open_model_project(picker, &mut exit, &name);
        say(picker, answer);
    }
    if let Some(path) = picker.importing.take() {
        let answer = import_model(picker, &mut exit, &path);
        say(picker, answer);
    }
    if let Some((game, base, name)) = making {
        let answer = open(picker, &mut exit, (game, &name, &name), Some(&base));
        say(picker, answer);
    }
    if let Some((game, module, project)) = opening {
        let answer = open(picker, &mut exit, (game, &module, &project), None);
        say(picker, answer);
    }
}

/// The models of `models` that a search and a kind leave.
fn shown<'a>(models: &'a [Listed], search: &str, kind: Option<Kind>) -> Vec<&'a Listed> {
    let search = search.to_ascii_lowercase();
    models
        .iter()
        .filter(|model| kind.is_none_or(|kind| model.kind == kind))
        .filter(|model| search.is_empty() || model.name.contains(&search))
        .collect()
}

/// The Models tab's list of `game`'s models, with a filter for each kind.
fn model_list(ui: &mut egui::Ui, picker: &mut Picker, game: Game) {
    let empty = Models::default();
    let models = picker.models.get(game.key()).unwrap_or(&empty);
    ui.horizontal_wrapped(|ui| {
        let all = shown(&models.listed, &picker.search, None).len();
        ui.selectable_value(&mut picker.kind, None, format!("All ({all})"));
        for kind in Kind::ALL {
            let count = shown(&models.listed, &picker.search, Some(kind)).len();
            ui.selectable_value(
                &mut picker.kind,
                Some(kind),
                format!("{} ({count})", kind.plural()),
            );
        }
        if !models.done {
            ui.separator();
            ui.spinner();
            ui.label("Reading models…");
        }
    });
    let rows = shown(&models.listed, &picker.search, picker.kind);
    let mut clicked = None;
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show_rows(ui, 22.0, rows.len(), |ui, range| {
            // A Jedi Academy model's name is its path, so its column is
            // wider.
            let width = if game == Game::JediAcademy {
                460.0
            } else {
                220.0
            };
            for model in &rows[range] {
                let picked = picker.model.as_ref() == Some(&(game, model.name.clone()));
                ui.horizontal(|ui| {
                    let row = ui
                        .allocate_ui(egui::vec2(width, 20.0), |ui| {
                            ui.set_min_width(width);
                            ui.selectable_label(picked, &model.name)
                        })
                        .inner;
                    if row.clicked() {
                        clicked = Some((model.name.clone(), false));
                    }
                    if row.double_clicked() {
                        clicked = Some((model.name.clone(), true));
                    }
                    ui.allocate_ui(egui::vec2(90.0, 20.0), |ui| {
                        ui.set_min_width(90.0);
                        ui.label(model.kind.single());
                    });
                    ui.label(egui::RichText::new(source(model)).weak());
                });
            }
        });
    if let Some((name, now)) = clicked {
        picker.model = Some((game, name));
        picker.view_model |= now;
    }
}

/// The selected model, as the Models tab lists it.
fn selected_model(picker: &Picker) -> Option<(Game, &Listed)> {
    let (game, name) = picker.model.as_ref()?;
    let models = picker.models.get(game.key())?;
    let model = models.listed.iter().find(|model| &model.name == name)?;
    Some((*game, model))
}

/// The viewer started on the selected model (`model_view`), and the picker
/// closed. A model selected by name (`edit model`) before the list holds
/// it is opened from the game's shared data. A headless picker (a check)
/// names what it would start.
fn view_model(
    picker: &mut Picker,
    exit: &mut MessageWriter<AppExit>,
) -> Result<Option<String>, String> {
    picker.view_model = false;
    let (game, name) = picker.model.clone().ok_or("Select a model first.")?;
    let level = selected_model(picker).and_then(|(_, model)| model.module.clone());
    let mut args = vec!["--models".to_string()];
    args.extend(level.map(|level| format!("--level={level}")));
    args.extend(["--".to_string(), game.key().to_string(), name]);
    start(picker, exit, args, "viewer")
}

/// The viewer started on the FBX file at `path` (`model_view`), and the
/// picker closed. A headless picker (a check) names what it would start.
fn import_model(
    picker: &Picker,
    exit: &mut MessageWriter<AppExit>,
    path: &str,
) -> Result<Option<String>, String> {
    if !std::path::Path::new(path).is_file() {
        return Err(format!("No file at {path}."));
    }
    let args = ["--models", "--", "fbx", path].map(str::to_string).to_vec();
    start(picker, exit, args, "viewer")
}

/// The model projects, in the left panel while the Models tab is shown:
/// the one clicked, if any.
fn model_project_list(ui: &mut egui::Ui, picker: &Picker) -> Option<String> {
    ui.heading("Model projects");
    if picker.model_projects.is_empty() {
        ui.label(
            "No model projects yet. Import an FBX file, then create a project in the model \
             viewer.",
        );
    }
    let mut clicked = None;
    egui::ScrollArea::vertical().show(ui, |ui| {
        for project in &picker.model_projects {
            let source = project.source.rsplit('/').next().unwrap_or(&project.source);
            let mut text = egui::text::LayoutJob::default();
            text.append(
                &project.name,
                0.0,
                egui::TextFormat {
                    font_id: egui::FontId::proportional(15.0),
                    color: ui.visuals().strong_text_color(),
                    ..Default::default()
                },
            );
            text.append(
                &format!("\n{source}, scale ×{:.3}", project.adjust.scale),
                0.0,
                egui::TextFormat {
                    font_id: egui::FontId::proportional(12.0),
                    color: ui.visuals().weak_text_color(),
                    ..Default::default()
                },
            );
            let row = ui.add(
                egui::Button::new(text)
                    .wrap_mode(egui::TextWrapMode::Wrap)
                    .min_size(egui::vec2(ui.available_width(), 0.0)),
            );
            if row.clicked() {
                clicked = Some(project.name.clone());
            }
        }
    });
    clicked
}

/// The Models tab's bottom bar: Import FBX, the model selected, where it is
/// from, and Open.
fn model_bar(ui: &mut egui::Ui, picker: &mut Picker) {
    ui.horizontal(|ui| {
        if ui
            .button("Import FBX")
            .on_hover_text("Open an FBX model made in another program in the model viewer.")
            .clicked()
        {
            picker.importing = rfd::FileDialog::new()
                .set_title("Import model")
                .add_filter("FBX model", &["fbx"])
                .pick_file()
                .map(|path| path.display().to_string());
        }
        ui.separator();
        let found = selected_model(picker);
        let open = ui
            .add_enabled(found.is_some(), egui::Button::new("Open"))
            .on_hover_text("Open the model in the model viewer (double-click a row).");
        let open = open.clicked();
        ui.separator();
        match found {
            Some((game, model)) => {
                ui.label(format!("{} {}", game_label(game), model.name));
                ui.separator();
                ui.label(model.kind.single());
                ui.separator();
                ui.label(source(model));
            }
            None => {
                ui.label("No model selected");
            }
        }
        if let Some(message) = &picker.message {
            ui.separator();
            ui.label(message);
        }
        picker.view_model |= open;
    });
}

/// Where a model is found, as its row and the bottom bar say.
fn source(model: &Listed) -> String {
    match (&model.module, model.from_mod) {
        (_, true) => "From a mod".to_string(),
        (Some(module), false) => format!("Level {module}"),
        (None, false) => "Base game".to_string(),
    }
}

/// The agent link's turn: the inbox's commands run, and `live.json`
/// written with what the picker shows.
fn link(mut picker: ResMut<Picker>, mut exit: MessageWriter<AppExit>) {
    let Some(mut link) = picker.link.take() else {
        return;
    };
    link.tick(
        &mut *picker,
        |picker, words, folder| command(picker, &mut exit, words, Some(folder)),
        live,
    );
    picker.link = Some(link);
}

/// The picture of the window that the link's `shot` asked for.
fn take_shot(mut picker: ResMut<Picker>, mut commands: Commands) {
    if let Some(path) = picker
        .link
        .as_mut()
        .and_then(crate::agent::WindowLink::take_shot)
    {
        crate::agent::screenshot(&mut commands, path);
    }
}

/// What the picker shows, for the agent link's `live.json`.
fn live(picker: &Picker) -> serde_json::Value {
    let model = selected_model(picker).map(|(game, model)| {
        serde_json::json!({
            "game": game.key(),
            "name": model.name,
            "kind": model.kind.key(),
            "level": model.module,
            "from_mod": model.from_mod,
        })
    });
    serde_json::json!({
        "window": "picker",
        "showing": if picker.showing_models { "models" } else { "levels" },
        "tab": picker.games.get(picker.tab).map(|(game, _)| game.key()),
        "kind": picker.kind.map(Kind::key),
        "search": picker.search,
        "model": model,
        "level": picker.picked.as_ref().map(|(game, module)| {
            serde_json::json!({ "game": game.key(), "module": module })
        }),
        "message": picker.message,
        "models": picker.models.iter().map(|(game, models)| (
            game.to_string(),
            serde_json::json!({ "count": models.listed.len(), "done": models.done }),
        )).collect::<serde_json::Map<String, serde_json::Value>>(),
        "model_projects": picker.model_projects.iter().map(|project| serde_json::json!({
            "name": project.name,
            "folder": project.folder,
            "source": project.source,
        })).collect::<Vec<_>>(),
        "projects": picker.projects.iter().map(|p| serde_json::json!({
            "name": p.name, "game": p.game, "module": p.module,
        })).collect::<Vec<_>>(),
    })
}

/// The picker's facts for `dump`.
fn publish(picker: Res<Picker>, mut facts: ResMut<console::DumpFacts>) {
    if !facts.wanted() {
        return;
    }
    facts.0.insert(
        "picker".into(),
        serde_json::json!({
            "games": picker.games.iter().map(|(game, modules)| serde_json::json!({
                "game": game.key(),
                "modules": modules.len(),
                "named": modules.iter().filter(|m| m.name.is_some()).count(),
            })).collect::<Vec<_>>(),
            "projects": picker.projects.iter().map(|p| serde_json::json!({
                "name": p.name, "game": p.game, "module": p.module,
            })).collect::<Vec<_>>(),
            "showing_models": picker.showing_models,
            "models": picker.models.iter().map(|(game, models)| serde_json::json!({
                "game": game,
                "done": models.done,
                "count": models.listed.len(),
                "from_mods": models.listed.iter().filter(|m| m.from_mod).count(),
                "kinds": Kind::ALL.into_iter().map(|kind| (
                    kind.key().to_string(),
                    models.listed.iter().filter(|m| m.kind == kind).count().into(),
                )).collect::<serde_json::Map<String, serde_json::Value>>(),
                "shown": shown(&models.listed, &picker.search, picker.kind)
                    .iter().take(20).map(|m| m.name.clone()).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "message": picker.message,
        }),
    );
}
