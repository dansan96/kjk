//! Model projects: an imported model kept with how it is fitted to the
//! games, so the model viewer opens it again as it was left, and a level
//! project can use it later (`docs/LEVEL-EDIT.md`, "Model projects").
//!
//! Each model project is a folder of its own in the model projects' folder
//! (`root`), apart from the level editor's projects. The folder holds:
//!
//! - `model.toml`: the project's name, the path of its source file inside
//!   the folder, the adjustment (`Adjustment`), and the hooks, each a
//!   `[[hook]]` table with its `name` and its `point`, and how it is
//!   exported (`[export]`, `ExportSettings`).
//! - `source/`: a copy of the file the model was imported from, and of
//!   each texture file it named beside it. The import reads the copy, so
//!   the project does not change when the original files move or change.

use std::path::{Path, PathBuf};

/// The file that marks a folder as a model project.
pub const PROJECT_FILE: &str = "model.toml";

/// The folder in a project that holds its copies of the source files.
pub const SOURCE_FOLDER: &str = "source";
/// The folder beside the source folder that a new source is written into
/// first (`take_new_source`), and that is gone once the new source is in
/// place.
const INCOMING_FOLDER: &str = "source-incoming";

/// The folder in `source/` that keeps the sources a project had before
/// (`ModelProject::take_new_source`).
pub const HISTORY_FOLDER: &str = "history";

/// The folder that holds the model projects: `KJK_MODEL_PROJECTS` when it
/// is set, else `model-projects` in kjk's own folder, beside the level
/// editor's `projects`.
pub fn root(var: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    var("KJK_MODEL_PROJECTS")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| store::kjk_folder(&var).map(|folder| folder.join("model-projects")))
}

/// What is wrong with `name` as a model project's name, if anything is.
/// The name is a folder's name: 1 to 64 characters, each a lowercase
/// letter, a digit, `-` or `_`.
pub fn name_problem(name: &str) -> Option<String> {
    if name.is_empty() || name.len() > 64 {
        return Some("use 1 to 64 characters".to_string());
    }
    let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_';
    (!name.chars().all(allowed))
        .then(|| "use lowercase letters, digits, hyphens and underscores".to_string())
}

/// How a model is fitted to the games: the point of the model as read, in
/// meters, that is its origin; then a turn around that origin, as a
/// quaternion (x, y, z, w); then a scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Adjustment {
    pub origin: [f32; 3],
    pub turn: [f32; 4],
    pub scale: f32,
}

impl Default for Adjustment {
    fn default() -> Adjustment {
        Adjustment {
            origin: [0.0; 3],
            turn: [0.0, 0.0, 0.0, 1.0],
            scale: 1.0,
        }
    }
}

/// A joint of a body's skeleton fitted by hand to the model (`rig`): turned
/// by `turn` (a quaternion, x y z w), scaled by `scale` and moved by
/// `offset` (meters), all about where the joint stands, in the skeleton's
/// space. Every joint under it is carried along. The rig binds the model to
/// the fitted skeleton, then carries it back onto the KOTOR skeleton, whose
/// joints stay where they are.
#[derive(Debug, Clone, PartialEq)]
pub struct JointFit {
    pub joint: String,
    pub turn: [f32; 4],
    pub offset: [f32; 3],
    pub scale: f32,
}

impl JointFit {
    /// The joint `joint`, not fitted yet.
    pub fn new(joint: &str) -> JointFit {
        JointFit {
            joint: joint.to_string(),
            turn: [0.0, 0.0, 0.0, 1.0],
            offset: [0.0; 3],
            scale: 1.0,
        }
    }

    /// Whether the fit leaves the joint where it is.
    pub fn is_none(&self) -> bool {
        *self == JointFit::new(&self.joint)
    }
}

/// A model project, as its `model.toml` has it.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelProject {
    pub name: String,
    pub folder: PathBuf,
    /// The source file's path inside the folder, with `/` between parts.
    pub source: String,
    pub adjust: Adjustment,
    /// The model's hooks: points the game finds by name, such as a gun's
    /// `bullethook`. Each point is of the model as read, in meters, so it
    /// moves with the model when the adjustment changes.
    pub hooks: Vec<(String, [f32; 3])>,
    /// How the model is exported (`export`).
    pub export: ExportSettings,
    /// The joints of a body's skeleton fitted by hand to the model, for the
    /// next rig (`rig`). Each joint is fitted at most once.
    pub fits: Vec<JointFit>,
    /// Whether the rig keeps the joints where the fits put them, so the body
    /// keeps the model's proportions, such as longer arms (milestone 9,
    /// "option B"). Off, the joints stay where the KOTOR body has them, and
    /// the model is carried onto them. Kept as `keep_joints` in
    /// `model.toml`.
    pub keep_joints: bool,
    /// The game the project's body is for, by its key (`k1` or `tsl`), where
    /// kjk knows it: the game of the body its last rig used. The export
    /// compares the body's own clips with its supermodel's in this game
    /// (`export::files_with_inherited`). Kept as `game` in `model.toml`.
    pub game: Option<String>,
    /// Whether a rig with the game's head kept fits the body's collar to
    /// the head's neck: bends it in and closes what is left with a band
    /// (`rig::conform_neck`, `rig::bridge_neck`). Off, the body is only cut
    /// at the neck, for a creator who fits the collar by hand. On unless
    /// `model.toml` says `fit_neck = false`.
    pub fit_neck: bool,
}

/// How a model project is exported (`export::files`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ExportSettings {
    /// The model's resource name, such as `w_blstrrfl_001`: at most 16
    /// characters. Empty until it is chosen.
    pub model: String,
    /// The color texture's resource name, at most 16 characters. A model of
    /// several textures names the others with `_2`, `_3`, … after it.
    pub texture: String,
    /// The longest side the textures are made at most, in pixels; `None`
    /// keeps them as they are.
    pub size: Option<u32>,
    /// KOTOR's shine: the metallic map made into the color texture's alpha,
    /// with a TXI that names an environment map, as the games make metal
    /// shine without PBR.
    pub shine: bool,
    /// More names the model is exported under, such as the other variants
    /// of a game's weapon (`w_blstrrfl_002`). Each is a copy of the model
    /// under its own name, drawn with the same textures.
    pub also: Vec<String>,
    /// A body's supermodel, the model its animations come from. Empty for
    /// the one its source names (`Imported::supermodel`).
    pub supermodel: String,
}

/// What is wrong with `name` as a hook's name, if anything is: 1 to 31
/// characters, each a lowercase letter, a digit or `_`, as the games name
/// their nodes.
pub fn hook_problem(name: &str) -> Option<String> {
    if name.is_empty() || name.len() > 31 {
        return Some("use 1 to 31 characters".to_string());
    }
    let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    (!name.chars().all(allowed))
        .then(|| "use lowercase letters, digits and underscores".to_string())
}

impl ModelProject {
    /// A new project named `name` in `root`, made from the model file at
    /// `file`, with copies of it and of `textures` (the texture files the
    /// model named beside it) in its `source/` folder. Refused when the
    /// name is not one, or a folder of that name is there already.
    pub fn create(
        root: &Path,
        name: &str,
        file: &Path,
        textures: &[PathBuf],
    ) -> Result<ModelProject, String> {
        if let Some(problem) = name_problem(name) {
            return Err(format!("Invalid project name {name:?}: {problem}."));
        }
        let folder = root.join(name);
        if folder.exists() {
            return Err(format!("A model project named {name} already exists."));
        }
        let file_name = file
            .file_name()
            .ok_or(format!("{}: not a file", file.display()))?
            .to_string_lossy()
            .into_owned();
        let sources = folder.join(SOURCE_FOLDER);
        let made = (|| -> std::io::Result<()> {
            std::fs::create_dir_all(&sources)?;
            std::fs::copy(file, sources.join(&file_name))?;
            for texture in textures {
                if let Some(texture_name) = texture.file_name() {
                    std::fs::copy(texture, sources.join(texture_name))?;
                }
            }
            Ok(())
        })();
        let project = ModelProject {
            name: name.to_string(),
            folder: folder.clone(),
            source: format!("{SOURCE_FOLDER}/{file_name}"),
            adjust: Adjustment::default(),
            hooks: Vec::new(),
            export: ExportSettings::default(),
            fits: Vec::new(),
            keep_joints: false,
            fit_neck: true,
            game: None,
        };
        let saved = made
            .map_err(|error| format!("{}: {error}", folder.display()))
            .and_then(|()| project.save());
        if let Err(why) = saved {
            // What was copied before the failure goes again, so the name
            // is free for the next try. A folder that cannot be removed
            // stays, and the error says what failed first.
            let _ = std::fs::remove_dir_all(&folder);
            return Err(why);
        }
        Ok(project)
    }

    /// The model file at `file`, changed in another program, made the
    /// project's source, with copies of it and of `textures` (the texture
    /// files it names) in `source/`. The files `source/` held before move
    /// into `source/history/<n>/`, the first free number, so nothing is
    /// lost. The file holds the model as the project showed it, so the
    /// adjustment starts again from none, and the project takes `hooks`
    /// (points of the new file's model). Saved at once. The history
    /// folder's path from the project's folder, such as `source/history/1`.
    pub fn take_new_source(
        &mut self,
        file: &Path,
        textures: &[PathBuf],
        hooks: Vec<(String, [f32; 3])>,
    ) -> Result<String, String> {
        let file_name = file
            .file_name()
            .ok_or(format!("{}: not a file", file.display()))?
            .to_string_lossy()
            .into_owned();
        let sources = self.folder.join(SOURCE_FOLDER);
        let mut number = 1;
        while sources
            .join(HISTORY_FOLDER)
            .join(number.to_string())
            .exists()
        {
            number += 1;
        }
        let history = format!("{SOURCE_FOLDER}/{HISTORY_FOLDER}/{number}");
        let kept = self
            .folder
            .join(SOURCE_FOLDER)
            .join(HISTORY_FOLDER)
            .join(number.to_string());
        let shown = |error: std::io::Error| format!("{}: {error}", sources.display());
        // The new files are read before the old ones move, as they may be
        // among them.
        let mut incoming = vec![(file_name.clone(), std::fs::read(file).map_err(shown)?)];
        for texture in textures {
            if let Some(name) = texture.file_name() {
                let name = name.to_string_lossy().into_owned();
                if !incoming.iter().any(|(known, _)| *known == name) {
                    incoming.push((name, std::fs::read(texture).map_err(shown)?));
                }
            }
        }
        // The new files are written beside the source folder first. If one
        // does not write, nothing of the project has changed.
        let aside = self.folder.join(INCOMING_FOLDER);
        let _ = std::fs::remove_dir_all(&aside);
        let written = (|| {
            std::fs::create_dir_all(&aside)?;
            for (name, bytes) in &incoming {
                std::fs::write(aside.join(name), bytes)?;
            }
            Ok::<(), std::io::Error>(())
        })();
        if let Err(error) = written {
            let _ = std::fs::remove_dir_all(&aside);
            return Err(format!("{}: {error}", aside.display()));
        }
        // The old files go into the history, with the project's settings as
        // they were (`model.toml`), so `restore_previous_source` can go back
        // to both. A move that fails puts back the files already moved.
        std::fs::create_dir_all(&kept).map_err(shown)?;
        let settings = self.folder.join(PROJECT_FILE);
        if settings.is_file() {
            std::fs::copy(&settings, kept.join(PROJECT_FILE)).map_err(shown)?;
        }
        let mut moved: Vec<std::ffi::OsString> = Vec::new();
        let old: Vec<_> = (std::fs::read_dir(&sources).map_err(shown)?)
            .filter_map(Result::ok)
            .filter(|entry| entry.path().is_file())
            .map(|entry| entry.file_name())
            .collect();
        for name in old {
            if let Err(error) = std::fs::rename(sources.join(&name), kept.join(&name)) {
                for back in &moved {
                    let _ = std::fs::rename(kept.join(back), sources.join(back));
                }
                let _ = std::fs::remove_dir(&kept);
                let _ = std::fs::remove_dir_all(&aside);
                return Err(shown(error));
            }
            moved.push(name);
        }
        for (name, _) in &incoming {
            std::fs::rename(aside.join(name), sources.join(name)).map_err(shown)?;
        }
        let _ = std::fs::remove_dir_all(&aside);
        self.source = format!("{SOURCE_FOLDER}/{file_name}");
        self.adjust = Adjustment::default();
        self.hooks = hooks;
        // The fits were of the old source's skeleton.
        self.fits.clear();
        self.save()?;
        Ok(history)
    }

    /// The project's source replaced by `file` (and `textures`), the old
    /// one kept in the project's history as `take_new_source` keeps it, but
    /// with the adjustment, hooks and joint fits kept as they are: the new
    /// file holds the same model, edited in its own space. Saved at once.
    /// The history folder's path.
    pub fn replace_source(&mut self, file: &Path, textures: &[PathBuf]) -> Result<String, String> {
        let (adjust, hooks, fits) = (self.adjust, self.hooks.clone(), self.fits.clone());
        let history = self.take_new_source(file, textures, hooks)?;
        self.adjust = adjust;
        self.fits = fits;
        self.save()?;
        Ok(history)
    }

    /// The source the project had before its last change of source (a rig,
    /// Blender's file, or saved mesh edits) made its source again, with the
    /// adjustment, hooks, joint fits and rig settings it had then. The
    /// source it has now goes into the history like any other, so pressing
    /// it again goes forward. Refused when the last history folder holds no
    /// settings, as before this was kept. Saved at once. What to say.
    pub fn restore_previous_source(&mut self) -> Result<String, String> {
        let history = self.folder.join(SOURCE_FOLDER).join(HISTORY_FOLDER);
        let last = (std::fs::read_dir(&history).ok())
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok())
            .max()
            .ok_or("The project has no earlier source to go back to.")?;
        let kept = history.join(last.to_string());
        if !kept.join(PROJECT_FILE).is_file() {
            return Err(format!(
                "source/history/{last} holds no settings, as it was kept before kjk kept them, so \
                 it cannot be restored here. Its files are still there."
            ));
        }
        let before = ModelProject::open(&kept)?;
        let file_name = before
            .source
            .rsplit('/')
            .next()
            .unwrap_or(&before.source)
            .to_string();
        // The kept files are moved aside first, so the source that goes
        // into the history now takes the same number.
        let aside = self.folder.join("source-restore");
        let _ = std::fs::remove_dir_all(&aside);
        std::fs::rename(&kept, &aside).map_err(|error| format!("{}: {error}", kept.display()))?;
        let file = aside.join(&file_name);
        let textures: Vec<PathBuf> = (std::fs::read_dir(&aside).ok())
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.is_file() && *path != file)
            .filter(|path| path.file_name().is_some_and(|name| name != PROJECT_FILE))
            .collect();
        let taken = self.take_new_source(&file, &textures, before.hooks.clone());
        match taken {
            Ok(history) => {
                let _ = std::fs::remove_dir_all(&aside);
                self.adjust = before.adjust;
                self.fits = before.fits;
                self.keep_joints = before.keep_joints;
                self.game = before.game;
                self.fit_neck = before.fit_neck;
                self.save()?;
                Ok(format!(
                    "Went back to the source before the last change. The source it replaced is \
                     kept in {history}."
                ))
            }
            Err(why) => {
                // Nothing changed: the kept files go back where they were.
                let _ = std::fs::rename(&aside, &kept);
                Err(why)
            }
        }
    }

    /// The project in `folder`, read from its `model.toml`.
    pub fn open(folder: &Path) -> Result<ModelProject, String> {
        let path = folder.join(PROJECT_FILE);
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let document: toml_edit::DocumentMut = text
            .parse()
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let text_of = |key: &str| {
            (document.get(key).and_then(toml_edit::Item::as_str))
                .map(str::to_string)
                .ok_or(format!("{}: no {key}", path.display()))
        };
        let numbers = |key: &str| -> Option<Vec<f32>> {
            let list = document.get("adjust")?.get(key)?.as_array()?;
            (list.iter())
                .map(|value| {
                    (value.as_float())
                        .or_else(|| value.as_integer().map(|whole| whole as f64))
                        .map(|value| value as f32)
                })
                .collect()
        };
        let source = text_of("source")?;
        // The source is a file inside the folder, never a path out of it.
        if source
            .split('/')
            .any(|part| part.is_empty() || part == "..")
            || source.contains('\\')
        {
            return Err(format!(
                "{}: source {source:?} is not inside the project",
                path.display()
            ));
        }
        let mut adjust = Adjustment::default();
        if let Some(origin) = numbers("origin").and_then(|list| <[f32; 3]>::try_from(list).ok()) {
            adjust.origin = origin;
        }
        if let Some(turn) = numbers("turn").and_then(|list| <[f32; 4]>::try_from(list).ok()) {
            adjust.turn = turn;
        }
        if let Some(scale) = (document.get("adjust"))
            .and_then(|table| table.get("scale"))
            .and_then(|value| {
                value
                    .as_float()
                    .or_else(|| value.as_integer().map(|n| n as f64))
            })
        {
            adjust.scale = scale as f32;
        }
        // Each `[[hook]]`: its name and its point. A hook that does not
        // read is left out.
        let hooks = (document.get("hook"))
            .and_then(toml_edit::Item::as_array_of_tables)
            .map(|tables| {
                (tables.iter())
                    .filter_map(|table| {
                        let name = table.get("name")?.as_str()?.to_string();
                        let point: Vec<f32> = (table.get("point")?.as_array()?.iter())
                            .map(|value| {
                                (value.as_float())
                                    .or_else(|| value.as_integer().map(|whole| whole as f64))
                                    .map(|value| value as f32)
                            })
                            .collect::<Option<_>>()?;
                        hook_problem(&name).is_none().then_some(())?;
                        Some((name, <[f32; 3]>::try_from(point).ok()?))
                    })
                    .collect()
            })
            .unwrap_or_else(Vec::new);
        // The export's settings: each one that does not read is the default.
        let setting = |key: &str| document.get("export").and_then(|table| table.get(key));
        let export = ExportSettings {
            model: (setting("model").and_then(toml_edit::Item::as_str))
                .map_or_else(String::new, str::to_string),
            texture: (setting("texture").and_then(toml_edit::Item::as_str))
                .map_or_else(String::new, str::to_string),
            size: (setting("size").and_then(toml_edit::Item::as_integer))
                .and_then(|size| u32::try_from(size).ok())
                .filter(|size| *size > 0),
            shine: (setting("shine").and_then(toml_edit::Item::as_bool)).unwrap_or(false),
            supermodel: (setting("supermodel").and_then(toml_edit::Item::as_str))
                .map_or_else(String::new, str::to_string),
            also: (setting("also").and_then(toml_edit::Item::as_array)).map_or_else(
                Vec::new,
                |names| {
                    names
                        .iter()
                        .filter_map(|name| name.as_str().map(str::to_string))
                        .collect()
                },
            ),
        };
        // Each `[[fit]]`: a joint fitted by hand. A fit that does not read
        // is left out.
        let floats = |item: Option<&toml_edit::Item>| -> Option<Vec<f32>> {
            (item?.as_array()?.iter())
                .map(|value| {
                    (value.as_float())
                        .or_else(|| value.as_integer().map(|whole| whole as f64))
                        .map(|value| value as f32)
                })
                .collect()
        };
        let fits = (document.get("fit"))
            .and_then(toml_edit::Item::as_array_of_tables)
            .map(|tables| {
                (tables.iter())
                    .filter_map(|table| {
                        let joint = table.get("joint")?.as_str()?.to_string();
                        let turn = <[f32; 4]>::try_from(floats(table.get("turn"))?).ok()?;
                        let offset = <[f32; 3]>::try_from(floats(table.get("offset"))?).ok()?;
                        let scale = (table.get("scale")?.as_float())
                            .or_else(|| table.get("scale")?.as_integer().map(|n| n as f64))?
                            as f32;
                        Some(JointFit {
                            joint,
                            turn,
                            offset,
                            scale,
                        })
                    })
                    .collect()
            })
            .unwrap_or_else(Vec::new);
        Ok(ModelProject {
            name: text_of("name")?,
            folder: folder.to_path_buf(),
            source,
            adjust,
            hooks,
            export,
            fits,
            fit_neck: match document.get("fit_neck") {
                None => true,
                Some(item) => item.as_bool().ok_or(format!(
                    "{}: fit_neck must be true or false",
                    folder.join(PROJECT_FILE).display()
                ))?,
            },
            keep_joints: match document.get("keep_joints") {
                None => false,
                Some(item) => item.as_bool().ok_or(format!(
                    "{}: keep_joints must be true or false",
                    folder.join(PROJECT_FILE).display()
                ))?,
            },
            game: match document.get("game") {
                None => None,
                Some(item) => Some(item.as_str().map(str::to_string).ok_or(format!(
                    "{}: game must be text, such as \"k1\"",
                    folder.join(PROJECT_FILE).display()
                ))?),
            },
        })
    }

    /// This project, as it is now, kept as a new project named `name` in
    /// `root`: its folder copied (but its `rig` work folder), and its
    /// `model.toml` written with this project's state. Refused when the
    /// name is not one, or a project of that name exists. The new project.
    pub fn save_as(&self, root: &Path, name: &str) -> Result<ModelProject, String> {
        if let Some(problem) = name_problem(name) {
            return Err(format!("Invalid project name {name:?}: {problem}."));
        }
        let folder = root.join(name);
        if folder.exists() {
            return Err(format!("A model project named {name} already exists."));
        }
        fn copy(from: &Path, to: &Path) -> Result<(), String> {
            let shown = |error: std::io::Error| format!("{}: {error}", from.display());
            std::fs::create_dir_all(to).map_err(shown)?;
            for entry in std::fs::read_dir(from).map_err(shown)? {
                let entry = entry.map_err(shown)?;
                let path = entry.path();
                if path.is_dir() {
                    if entry.file_name() == "rig" {
                        continue;
                    }
                    copy(&path, &to.join(entry.file_name()))?;
                } else {
                    std::fs::copy(&path, to.join(entry.file_name())).map_err(shown)?;
                }
            }
            Ok(())
        }
        if let Err(why) = copy(&self.folder, &folder) {
            // A half-copied project would block the name and not open.
            let _ = std::fs::remove_dir_all(&folder);
            return Err(why);
        }
        let mut copied = self.clone();
        copied.name = name.to_string();
        copied.folder = folder;
        copied.save()?;
        Ok(copied)
    }

    /// The source file's path on disk.
    pub fn source_path(&self) -> PathBuf {
        self.source
            .split('/')
            .fold(self.folder.clone(), |path, part| path.join(part))
    }

    /// Writes `model.toml`, beside then over the old one.
    pub fn save(&self) -> Result<(), String> {
        let list = |values: &[f32]| {
            let mut array = toml_edit::Array::new();
            for value in values {
                array.push(f64::from(*value));
            }
            toml_edit::value(array)
        };
        let mut document = toml_edit::DocumentMut::new();
        document["name"] = toml_edit::value(self.name.as_str());
        document["source"] = toml_edit::value(self.source.as_str());
        if self.keep_joints {
            document["keep_joints"] = toml_edit::value(true);
        }
        if let Some(game) = &self.game {
            document["game"] = toml_edit::value(game.as_str());
        }
        if !self.fit_neck {
            document["fit_neck"] = toml_edit::value(false);
        }
        let mut adjust = toml_edit::Table::new();
        adjust["scale"] = toml_edit::value(f64::from(self.adjust.scale));
        adjust["turn"] = list(&self.adjust.turn);
        adjust["origin"] = list(&self.adjust.origin);
        document["adjust"] = toml_edit::Item::Table(adjust);
        let mut export = toml_edit::Table::new();
        export["model"] = toml_edit::value(self.export.model.as_str());
        export["texture"] = toml_edit::value(self.export.texture.as_str());
        if let Some(size) = self.export.size {
            export["size"] = toml_edit::value(i64::from(size));
        }
        export["shine"] = toml_edit::value(self.export.shine);
        if !self.export.supermodel.is_empty() {
            export["supermodel"] = toml_edit::value(self.export.supermodel.as_str());
        }
        if !self.export.also.is_empty() {
            let mut names = toml_edit::Array::new();
            for name in &self.export.also {
                names.push(name.as_str());
            }
            export["also"] = toml_edit::value(names);
        }
        document["export"] = toml_edit::Item::Table(export);
        if !self.hooks.is_empty() {
            let mut hooks = toml_edit::ArrayOfTables::new();
            for (name, point) in &self.hooks {
                let mut hook = toml_edit::Table::new();
                hook["name"] = toml_edit::value(name.as_str());
                hook["point"] = list(point);
                hooks.push(hook);
            }
            document["hook"] = toml_edit::Item::ArrayOfTables(hooks);
        }
        if !self.fits.is_empty() {
            let mut fits = toml_edit::ArrayOfTables::new();
            for fit in &self.fits {
                let mut table = toml_edit::Table::new();
                table["joint"] = toml_edit::value(fit.joint.as_str());
                table["turn"] = list(&fit.turn);
                table["offset"] = list(&fit.offset);
                table["scale"] = toml_edit::value(f64::from(fit.scale));
                fits.push(table);
            }
            document["fit"] = toml_edit::Item::ArrayOfTables(fits);
        }
        let text = format!(
            "# A model project of kjk's level editor (docs/LEVEL-EDIT.md, \"Model projects\").\n{document}"
        );
        let path = self.folder.join(PROJECT_FILE);
        let fresh = self.folder.join(format!("{PROJECT_FILE}.new"));
        std::fs::write(&fresh, text)
            .and_then(|()| std::fs::rename(&fresh, &path))
            .map_err(|error| format!("{}: {error}", path.display()))
    }
}

/// The model projects in `root`, by name, the most recently changed
/// first. A folder without a `model.toml` that reads is left out.
pub fn list(root: &Path) -> Vec<ModelProject> {
    let mut found: Vec<(Option<std::time::SystemTime>, ModelProject)> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let project = ModelProject::open(&entry.path()).ok()?;
            let changed = std::fs::metadata(entry.path().join(PROJECT_FILE))
                .and_then(|meta| meta.modified())
                .ok();
            Some((changed, project))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.name.cmp(&b.1.name)));
    found.into_iter().map(|(_, project)| project).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new source from another program: the old one moves into
    /// `source/history/1`, the project names the new file, its adjustment
    /// starts again from none and it takes the hooks given. A second new
    /// source goes to `source/history/2`.
    #[test]
    fn a_new_source_keeps_the_old_one() {
        let models = Path::new(env!("CARGO_MANIFEST_DIR")).join("../approved_tests/models");
        let root = std::env::temp_dir().join(format!("kjk-model-history-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let mut project = ModelProject::create(&root, "box", &models.join("box.fbx"), &[]).unwrap();
        project.adjust.scale = 2.0;
        project.save().unwrap();
        let changed = root.join("changed.fbx");
        std::fs::copy(models.join("box.fbx"), &changed).unwrap();

        let history = project
            .take_new_source(
                &changed,
                &[],
                vec![("bullethook".to_string(), [1.0, 0.0, 0.0])],
            )
            .unwrap();
        assert_eq!(history, "source/history/1");
        assert!(project.folder.join("source/history/1/box.fbx").is_file());
        assert!(!project.folder.join("source/box.fbx").exists());
        assert_eq!(project.source, "source/changed.fbx");
        assert_eq!(project.adjust, Adjustment::default());
        let read = ModelProject::open(&project.folder).unwrap();
        assert_eq!(read.source, "source/changed.fbx");
        assert_eq!(
            read.hooks,
            vec![("bullethook".to_string(), [1.0, 0.0, 0.0])]
        );

        let again = project.take_new_source(&changed, &[], Vec::new()).unwrap();
        assert_eq!(again, "source/history/2");
        assert!(
            project
                .folder
                .join("source/history/2/changed.fbx")
                .is_file()
        );
        std::fs::remove_dir_all(&root).unwrap();
    }
}
