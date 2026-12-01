//! The games' models, as the picker's Models tab lists them: each model's
//! name, its kind, and where it is found.
//!
//! A KOTOR model's kind comes from the game's tables, so a model is sorted
//! the way the game uses it. A room is a model that a level's layout
//! places. A head is named in `heads.2da`, a body or a creature in
//! `appearance.2da`, a door in `genericdoors.2da` and a placeable in
//! `placeables.2da`. A model no table names is sorted by its name's start,
//! as the games name their models: `w_` is a weapon, `plc_` a placeable
//! and `dor_` a door. Any other model is listed as other.
//!
//! A Jedi Academy model's kind comes from its folder: `models/weapons2/`
//! holds the weapons, `models/players/` the characters and
//! `models/map_objects/` the props.

use std::collections::{BTreeMap, BTreeSet};

use fmt_odyssey::ResType;
use vfs::resolver::Resolver;

/// What a model is used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    Weapon,
    Head,
    Body,
    Placeable,
    Door,
    Room,
    Other,
}

impl Kind {
    pub(crate) const ALL: [Kind; 7] = [
        Kind::Weapon,
        Kind::Head,
        Kind::Body,
        Kind::Placeable,
        Kind::Door,
        Kind::Room,
        Kind::Other,
    ];

    /// The kind's name in the picker, in the plural, as a filter names it.
    pub(crate) fn plural(self) -> &'static str {
        match self {
            Kind::Weapon => "Weapons",
            Kind::Head => "Heads",
            Kind::Body => "Bodies",
            Kind::Placeable => "Placeables",
            Kind::Door => "Doors",
            Kind::Room => "Rooms",
            Kind::Other => "Other",
        }
    }

    /// The kind's name in a model's row.
    pub(crate) fn single(self) -> &'static str {
        match self {
            Kind::Weapon => "Weapon",
            Kind::Head => "Head",
            Kind::Body => "Body",
            Kind::Placeable => "Placeable",
            Kind::Door => "Door",
            Kind::Room => "Room",
            Kind::Other => "Other",
        }
    }

    /// The word for the kind in commands and dumps.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Kind::Weapon => "weapons",
            Kind::Head => "heads",
            Kind::Body => "bodies",
            Kind::Placeable => "placeables",
            Kind::Door => "doors",
            Kind::Room => "rooms",
            Kind::Other => "other",
        }
    }

    pub(crate) fn from_key(key: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|kind| kind.key() == key)
    }
}

/// One model the picker lists.
#[derive(Debug, Clone)]
pub(crate) struct Listed {
    /// The model's name: a KOTOR model's resref, or a Jedi Academy model's
    /// path inside the game's archives.
    pub(crate) name: String,
    pub(crate) kind: Kind,
    /// For a KOTOR model that only a level's own archives hold: the first
    /// such level. A model of the shared data has none.
    pub(crate) module: Option<String>,
    /// Whether a mod in the game's `override/` folder brings the model.
    pub(crate) from_mod: bool,
    /// Who wears the model, as the game's tables name them: the labels of
    /// the `appearance.2da` rows that use it as a body, or whose head it
    /// is, such as `Party_NPC_Carth`. Empty for any other model.
    pub(crate) label: String,
}

/// The kinds the KOTOR game's tables give its models.
struct Tables {
    kinds: BTreeMap<String, Kind>,
    labels: BTreeMap<String, String>,
}

impl Tables {
    fn read(resolver: &Resolver) -> Tables {
        let mut kinds = BTreeMap::new();
        // The later tables win where two name one model.
        let mut add = |table: &str, columns: &[&str], kind: Kind| {
            let Some(table) = resolver.two_da(table) else {
                return;
            };
            for row in 0..table.cells.len() {
                for column in columns {
                    if let Some(model) = table.resref(row, column) {
                        kinds.insert(model, kind);
                    }
                }
            }
        };
        add("placeables", &["modelname"], Kind::Placeable);
        add("genericdoors", &["modelname"], Kind::Door);
        // A body has one model for each kind of armor, in columns `modela`
        // to `modelj`. A creature's one model is in the column `race`.
        let bodies: Vec<String> = ('a'..='j')
            .map(|letter| format!("model{letter}"))
            .chain(["race".to_string()])
            .collect();
        let bodies: Vec<&str> = bodies.iter().map(String::as_str).collect();
        add("appearance", &bodies, Kind::Body);
        add("heads", &["head"], Kind::Head);
        // Who wears each body and head: the labels of the appearance rows
        // that name the body, or whose `normalhead` row of `heads.2da`
        // names the head.
        let mut labels: BTreeMap<String, String> = BTreeMap::new();
        let mut label = |model: String, who: &str| {
            let known = labels.entry(model).or_default();
            if !known.split(' ').any(|word| word.eq_ignore_ascii_case(who)) {
                if !known.is_empty() {
                    known.push(' ');
                }
                known.push_str(who);
            }
        };
        let heads = resolver.two_da("heads");
        if let Some(appearance) = resolver.two_da("appearance") {
            for row in 0..appearance.cells.len() {
                let Some(who) = appearance.text(row, "label") else {
                    continue;
                };
                for column in &bodies {
                    if let Some(model) = appearance.resref(row, column) {
                        label(model, &who);
                    }
                }
                let head = (appearance.int(row, "normalhead"))
                    .and_then(|at| usize::try_from(at).ok())
                    .zip(heads.as_ref())
                    .and_then(|(at, heads)| heads.resref(at, "head"));
                if let Some(head) = head {
                    label(head, &who);
                }
            }
        }
        Tables { kinds, labels }
    }

    fn label(&self, model: &str) -> String {
        self.labels.get(model).cloned().unwrap_or_else(String::new)
    }

    fn kind(&self, model: &str) -> Kind {
        if let Some(kind) = self.kinds.get(model) {
            *kind
        } else if model.starts_with("w_") {
            Kind::Weapon
        } else if model.starts_with("plc_") {
            Kind::Placeable
        } else if model.starts_with("dor_") {
            Kind::Door
        } else {
            Kind::Other
        }
    }
}

/// The models that the layouts among `layouts` place.
fn rooms(resolver: &Resolver, layouts: &[String]) -> BTreeSet<String> {
    layouts
        .iter()
        .filter_map(|layout| resolver.read(layout, ResType::LYT))
        .filter_map(|bytes| fmt_odyssey::lyt::Layout::parse(&bytes).ok())
        .flat_map(|layout| layout.rooms)
        .map(|room| room.model.to_ascii_lowercase())
        .collect()
}

/// The models of a KOTOR game's shared data: its archives and its
/// `override/` folder. Most levels' rooms are among them.
pub(crate) fn kotor_shared(resolver: &Resolver) -> Vec<Listed> {
    let tables = Tables::read(resolver);
    let rooms = rooms(resolver, &resolver.names(ResType::LYT));
    let mods: BTreeSet<String> = resolver.override_names(ResType::MDL).into_iter().collect();
    resolver
        .names(ResType::MDL)
        .into_iter()
        .map(|name| Listed {
            kind: if rooms.contains(&name) {
                Kind::Room
            } else {
                tables.kind(&name)
            },
            from_mod: mods.contains(&name),
            module: None,
            label: tables.label(&name),
            name,
        })
        .collect()
}

/// What one level adds to a KOTOR game's list: every model that only its
/// own archives hold, and the rooms its own layout places. `listed` names
/// the models already listed. A room among them is listed again with its
/// kind as a room (`Read::Models` keeps the later one).
pub(crate) fn kotor_module(
    resolver: &Resolver,
    module: &str,
    listed: &BTreeSet<String>,
) -> Vec<Listed> {
    let rooms = rooms(resolver, &resolver.module_names(ResType::LYT));
    let tables = Tables::read(resolver);
    let own: BTreeSet<String> = resolver.module_names(ResType::MDL).into_iter().collect();
    own.iter()
        .filter(|name| !listed.contains(*name))
        .chain(rooms.iter().filter(|room| listed.contains(*room)))
        .cloned()
        .map(|name| Listed {
            kind: if rooms.contains(&name) {
                Kind::Room
            } else {
                tables.kind(&name)
            },
            from_mod: false,
            module: own.contains(&name).then(|| module.to_string()),
            label: tables.label(&name),
            name,
        })
        .collect()
}

/// Jedi Academy's models among `files`, the paths in its archives and
/// folders.
pub(crate) fn ja<'a>(files: impl Iterator<Item = &'a str>) -> Vec<Listed> {
    let mut models: Vec<Listed> = files
        .filter(|path| {
            path.starts_with("models/") && (path.ends_with(".glm") || path.ends_with(".md3"))
        })
        .map(|path| Listed {
            kind: if path.starts_with("models/weapons2/") {
                Kind::Weapon
            } else if path.starts_with("models/players/") {
                Kind::Body
            } else if path.starts_with("models/map_objects/") {
                Kind::Placeable
            } else {
                Kind::Other
            },
            name: path.to_string(),
            module: None,
            from_mod: false,
            label: String::new(),
        })
        .collect();
    models.sort_by(|a, b| a.name.cmp(&b.name));
    models
}
