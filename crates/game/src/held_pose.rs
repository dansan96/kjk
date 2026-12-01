//! A KOTOR body holding a gun as the game holds one, posed without a
//! running game.
//!
//! The level editor's model viewer shows a weapon model in a character's
//! right hand with this (`Holder`). The pose is made by the same code that
//! poses a character in play:
//! - JA's skeleton plays the ready stance of the gun's wield through a
//!   `cast::Figure`, which is fed a made-up character state instead of the
//!   simulation's (`run`, `standing`).
//! - That pose is retargeted to the KOTOR body (`cast::BodyRig`), and the
//!   gun is held up toward a target ahead of its muzzle
//!   (`asset_ja::rig::Aim`), as `cast::gun_aim` holds a gun in play.
//! - A shot pushes the gun and turns the body as `recoil` says.
//!
//! The probes of the aim pose (`aim_pose_probes`) and of the firing motion
//! (`recoil::probes`) pose their bodies with the same parts. A walk is
//! posed as one moment of JA's walk (`Stance::Walking`), as the walking
//! probe poses it. `Holder::motion` gives the motion over time: a whole
//! stride, the raise of the gun, a shot's kick.

use std::collections::BTreeMap;
use std::sync::Arc;

use asset_ja::rig::{Aim, Eased, Posed, Side};
use asset_odyssey::hooks;
use asset_odyssey::model::ModelIr;
use bevy::prelude::*;
use sim::combat::saber::blades::Shown;
use sim::combat::sheet::Blaster;
use sim::combat::specials::Shooting;
use sim::motion::Anim;
use sim::skeleton::{Playback, Played};
use sim::{EntityState, Seat};
use vfs::Game;

use crate::aim_pose::Wield;
use crate::cast::{BodyRig, Figure, Rig, finger_hold};
use crate::recoil::{Firing, Push, Shots, Streak, Turn};
use crate::viewer::{LoadedScene, Placed};
use crate::weapons::GunShape;

/// The body and head a gun is shown held by: Carth's, as the firing
/// motion's probes pose.
pub const BODY: (&str, &str) = ("p_carthbb", "p_carthh");
/// The clip whose first frame closes a body's fingers, as play takes it
/// (`play::HANDS`).
const HANDS_CLIP: &str = "pause1";
/// How far ahead of the muzzle the gun aims (metres).
const AHEAD: f32 = 10.0;
/// How long the stance is played before the pose is taken (sim ms after
/// `AIM_FROM`): long enough for a raise to finish.
const SETTLE_MS: u64 = 600;

/// How long a walking body walks before its pose is taken (sim ms after
/// `AIM_FROM`): a moment of the stride with one foot forward.
const WALK_MS: u64 = 400;

/// One sim step (ms): the sim advances at 125 steps a second.
pub(crate) const STEP_MS: u64 = 8;
/// When the body starts to aim (sim ms): it stands ready until then.
pub(crate) const AIM_FROM: u64 = 1000;

/// JA's player skeleton, its animations and its hand and eye bolts.
pub(crate) struct Ja {
    pub(crate) rig: Rig,
    /// Where the eyes are: only the probes measure them.
    #[cfg_attr(not(feature = "probes"), allow(dead_code))]
    pub(crate) eyes: Option<asset_ja::Bolt>,
    pub(crate) body: EntityState,
}

impl Ja {
    pub(crate) fn load() -> Result<Ja, String> {
        let stack = crate::viewer_ja::stack(&crate::discover())?;
        let files = crate::viewer_ja::Files::base(&stack);
        let (glm, gla, gla_path) = crate::viewer_ja::glm_and_gla(&files, crate::stage::JA_BODY)?;
        let cfg = crate::viewer_ja::animation_cfg(&files, &gla_path)?;
        let sequences: BTreeMap<String, fmt_ja::animation_cfg::Sequence> = (cfg.sequences.iter())
            .map(|s| (s.name.to_ascii_uppercase(), s.clone()))
            .collect();
        let gla: &'static fmt_ja::ghoul2::Gla = Box::leak(Box::new(gla));
        let rig = Rig {
            gla,
            sequences,
            ja_sole: crate::viewer_rig::sole_height(&glm),
            quirks: false,
            hands: ["*r_hand", "*l_hand"].map(|tag| asset_ja::bolt(&glm, tag)),
            sabers: crate::weapons::Sabers::load(&files)?,
            events: Arc::new(asset_ja::events::Events::default()),
        };
        let mut world = sim::SimWorld::new(sim::WorldConfig::one_seat(), sim::Level::arena())
            .map_err(|error| error.to_string())?;
        let body = *world
            .snapshot()
            .body(Seat(0))
            .ok_or("the arena has no body")?;
        Ok(Ja {
            eyes: asset_ja::bolt(&glm, "*head_eyes"),
            rig,
            body,
        })
    }

    /// The part `anim` played from `start_ms`, looping or held at its end.
    pub(crate) fn part(&self, anim: Anim, start_ms: u64, looping: bool) -> Result<Shown, String> {
        let sequence =
            (self.rig.sequences.get(anim.name())).ok_or(format!("no {}", anim.name()))?;
        Ok(Shown {
            anim,
            flip: false,
            playback: Playback {
                start_frame: sequence.first_frame,
                end_frame: sequence.first_frame + sequence.frame_count,
                speed: sequence.frames_per_second.max(1) as f32 / 20.0,
                start_ms: start_ms as i64,
                looping,
                blend: None,
            },
            plays: Played::OWN,
        })
    }
}

/// What the body plays and how it shoots at one step.
pub(crate) struct Step {
    pub(crate) legs: Shown,
    pub(crate) torso: Shown,
    pub(crate) shooting: Shooting,
}

/// A wield's ready pose and shot, and the stance wield number.
pub(crate) fn gun(wield: Wield) -> (Anim, Anim, u8) {
    match wield {
        Wield::Pistol => (Anim::TORSO_WEAPONREADY2, Anim::BOTH_ATTACK2, 5),
        Wield::Pair => (Anim::TORSO_WEAPONREADY2, Anim::BOTH_ATTACK2, 6),
        Wield::Rifle => (Anim::TORSO_WEAPONREADY3, Anim::BOTH_ATTACK3, 7),
    }
}

/// A figure holding `wield`'s gun, followed each step to `end_ms` as
/// `step` says (`seat`: a seat acts through it), and measured by
/// `measure` after each step.
pub(crate) fn run<T>(
    ja: &Ja,
    (wield, seat, steps): (Wield, bool, std::ops::RangeInclusive<u64>),
    step: impl Fn(u64) -> Result<Step, String>,
    mut measure: impl FnMut(&Figure, u64) -> T,
) -> Result<Vec<T>, String> {
    let (ready, _, number) = gun(wield);
    let mut figure = Figure::new(&ja.rig, 0.0, ready.name());
    figure.hold_gun(number);
    let mut out = Vec::new();
    for now in steps.step_by(STEP_MS as usize) {
        let Step {
            legs,
            torso,
            shooting,
        } = step(now)?;
        let mut entity = ja.body;
        let (Some(player), Some(fighter)) = (entity.player.as_mut(), entity.fighter.as_mut())
        else {
            return Err("the arena's body is no fighter".into());
        };
        player.legs.anim = legs.anim;
        player.torso.anim = torso.anim;
        fighter.pose.legs = Some(legs);
        fighter.pose.torso = Some(torso);
        fighter.shooting = shooting;
        figure.follow(
            &ja.rig,
            (now, Default::default(), None),
            &entity,
            (true, seat),
        );
        out.push(measure(&figure, now));
    }
    Ok(out)
}

/// When [Aim] is let go of, for a body that never lets go of it.
pub(crate) const NEVER: u64 = u64::MAX;

/// The sim's raise at `now` after [Aim] was pressed at `from` and let go
/// of at `release`.
pub(crate) fn aimed(now: u64, from: u64, release: u64) -> Shooting {
    let mut shooting = Shooting::default();
    for at in (from..now).step_by(STEP_MS as usize) {
        shooting.aim_step(at < release, STEP_MS as u32);
    }
    shooting
}

/// Standing ready with `wield`'s gun, aiming from `AIM_FROM` until
/// `release`. The probes pose their bodies so.
#[cfg_attr(not(feature = "probes"), allow(dead_code))]
pub(crate) fn standing(
    ja: &Ja,
    wield: Wield,
    release: u64,
) -> impl Fn(u64) -> Result<Step, String> + '_ {
    let (ready, ..) = gun(wield);
    move |now| {
        Ok(Step {
            legs: ja.part(Anim::BOTH_STAND1, 0, true)?,
            torso: ja.part(ready, 0, true)?,
            shooting: aimed(now, AIM_FROM, release),
        })
    }
}

/// A node's place and turn (position, rotation).
pub(crate) type Place = (Vec3, Quat);
/// A node's parent, and its place and turn in its parent's space at rest.
pub(crate) type RestNode = (Option<usize>, Vec3, Quat);

/// Each node's place in the model's space (position, rotation) with its
/// parents in `rest` and its own place and turn in `locals`; a node with no
/// parent stands on `root`.
pub(crate) fn placed(
    rest: &[(Option<usize>, Vec3, Quat)],
    locals: &[(Vec3, Quat)],
    root: (Vec3, Quat),
) -> Vec<(Vec3, Quat)> {
    let mut globals: Vec<Option<(Vec3, Quat)>> = vec![None; locals.len()];
    fn of(
        node: usize,
        (rest, locals, root): (&[RestNode], &[Place], Place),
        globals: &mut [Option<Place>],
    ) -> Place {
        if let Some(done) = globals[node] {
            return done;
        }
        let (at, turn) = locals[node];
        let (p_at, p_turn) = match rest[node].0 {
            Some(parent) => of(parent, (rest, locals, root), globals),
            None => root,
        };
        let done = (p_at + p_turn * at, p_turn * turn);
        globals[node] = Some(done);
        done
    }
    (0..locals.len())
        .map(|node| of(node, (rest, locals, root), &mut globals))
        .collect()
}

/// Turns node `node` by `turn` in the model's space (`cast::turn_in_model`)
/// about its own place.
pub(crate) fn turn_local(
    rest: &[(Option<usize>, Vec3, Quat)],
    locals: &mut [(Vec3, Quat)],
    root: (Vec3, Quat),
    (node, turn): (usize, Quat),
) {
    let above = rest[node]
        .0
        .map_or(root.1, |parent| placed(rest, locals, root)[parent].1);
    locals[node].1 = (above.inverse() * turn * above * locals[node].1).normalize();
}

/// A gun held up toward `target`, pushed by `push`.
pub(crate) fn aim(
    side: Side,
    shape: &GunShape,
    (target, raise): (Vec3, f32),
    push: Push,
    support: Option<f32>,
) -> Aim {
    Aim {
        side,
        target,
        muzzle: shape.muzzle,
        barrel: shape.barrel,
        up: shape.up,
        support: support.map(|share| shape.foregrip(share)),
        butt: support.map(|_| (shape.seat, raise)),
        forward: 0.0,
        kick: (push.up_deg.to_radians(), push.back_m),
        shoulder: push.shoulder_deg.to_radians(),
        chest: push.chest_deg.to_radians(),
        weight: 1.0,
        hold: None,
        stow: None,
    }
}

/// Each node's place in the model's space (position, rotation): `body`'s
/// rest pose with `posed` over it, then each of `after`'s turns in the
/// model's space, in order (`cast::turn_in_model`).
pub(crate) fn globals(body: &BodyRig, posed: &Posed, after: &[(usize, Quat)]) -> Vec<Place> {
    let rest = &body.rest;
    let mut locals: Vec<Place> = rest.iter().map(|&(_, at, turn)| (at, turn)).collect();
    for &(node, rotation) in &posed.rotations {
        locals[node].1 = rotation;
    }
    if let Some((root, offset)) = posed.root {
        locals[root].0 = rest[root].1 + body.animation_scale * offset;
    }
    let root = (Vec3::ZERO, Quat::IDENTITY);
    for &(node, turn) in after {
        turn_local(rest, &mut locals, root, (node, turn));
    }
    placed(rest, &locals, root)
}

/// The index of `body`'s node `name`.
pub(crate) fn node_of(body: &BodyRig, name: &str) -> Option<usize> {
    let model = body.model();
    (0..model.nodes.len()).find(|&node| model.nodes[node].name.eq_ignore_ascii_case(name))
}

/// Each node's place (`globals`) with JA's `pose` retargeted to `body`,
/// its guns held up as `aims` say, then `turned` added about the body's
/// `right` axis, as `cast::recoil` adds them. A rifle's support hand then
/// takes the gun again, as `cast::regrip` does.
pub(crate) fn held_globals(
    body: &BodyRig,
    pose: &[asset_ja::g2::Local],
    aims: &[Aim],
    (off, now): (&mut Eased, f32),
    (turned, right): (&[Turn], Vec3),
) -> Vec<Place> {
    let retargeter = &body.retargeter;
    let posed = retargeter.pose(pose, Vec3::ZERO, (&[], aims, &[]), (off, now), 0.0);
    let mut after: Vec<(usize, Quat)> = (turned.iter())
        .filter_map(|turn| {
            let node = node_of(body, turn.node)?;
            Some((node, crate::recoil::rotation(turn, right, Vec3::Z)))
        })
        .collect();
    let globals_now = globals(body, &posed, &after);
    let [aim] = aims else {
        return globals_now;
    };
    let regrip = retargeter.regrip(&globals_now, aim);
    if regrip.is_empty() {
        return globals_now;
    }
    for (node, global) in regrip {
        let now = globals(body, &posed, &after)[node].1;
        after.push((node, (global * now.inverse()).normalize()));
    }
    globals(body, &posed, &after)
}

/// How a gun is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grip {
    /// In both hands, the left hand under the barrel, as a blaster rifle.
    Rifle,
    /// In the right hand alone, as a blaster pistol.
    Pistol,
}

impl Grip {
    fn wield(self) -> (Wield, Blaster) {
        match self {
            Grip::Rifle => (Wield::Rifle, Blaster::Rifle),
            Grip::Pistol => (Wield::Pistol, Blaster::Pistol),
        }
    }
}

/// What the body does with the gun.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stance {
    /// It stands ready, the gun at the hip.
    Ready,
    /// It aims, the gun raised before the eyes.
    Aimed,
    /// It aims and fires: the moment the shot's kick is at its peak.
    Shot,
    /// It walks with the gun held ready: one moment of JA's walk
    /// (`BOTH_WALK1`), the left foot forward.
    Walking,
    /// It runs with the gun held ready: one moment of JA's run
    /// (`BOTH_RUN1`).
    Running,
}

/// A KOTOR body that holds guns, with JA's skeleton that poses it.
pub struct Holder {
    /// JA's skeleton, shared by every body posed through `with_body`.
    ja: Arc<Ja>,
    body: BodyRig,
    /// The body (the first model) and its head, hung at its `headhook`
    /// node, with their textures.
    pub scene: LoadedScene,
    /// The body's right hand node, where a weapon hangs.
    pub hand: usize,
}

impl Holder {
    /// The KOTOR 1 body `body` with the head `head`. This needs Jedi
    /// Academy installed, whose skeleton poses every body in kjk.
    pub fn load(discovery: &vfs::Discovery, (body, head): (&str, &str)) -> Result<Holder, String> {
        let ja = Arc::new(Ja::load()?);
        let resolver = crate::viewer::resolver(discovery, Game::Kotor1, None)?;
        let mut cache = BTreeMap::new();
        let body_ir = crate::viewer::cached(&mut cache, &resolver, body)?
            .ok_or(format!("{body}.mdl: not found"))?;
        let head_ir = crate::viewer::cached(&mut cache, &resolver, head)?
            .ok_or(format!("{head}.mdl: not found"))?;
        let hook = body_ir
            .node_index(hooks::HEAD_HOOK)
            .ok_or(format!("{body}: no {}", hooks::HEAD_HOOK))?;
        let hand = body_ir
            .node_index(hooks::HANDS[0])
            .ok_or(format!("{body}: no {}", hooks::HANDS[0]))?;
        let hold = crate::viewer::clip(&mut cache, &resolver, Game::Kotor1, &body_ir, HANDS_CLIP)?
            .map_or_else(Vec::new, |clip| finger_hold(&clip));
        let rig = BodyRig::new(&body_ir, &ja.rig, hold);
        let models = vec![
            Placed::at(body_ir, [0.0; 3]),
            Placed {
                hook: Some((0, hook)),
                ..Placed::at(head_ir, [0.0; 3])
            },
        ];
        let (textures, missing) = crate::viewer::textures(&resolver, models.iter());
        Ok(Holder {
            ja,
            body: rig,
            scene: LoadedScene {
                name: body.to_string(),
                models,
                textures,
                missing,
                ..LoadedScene::default()
            },
            hand,
        })
    }

    /// Another body, posed by the same JA skeleton as this one: `body`, a
    /// model of `game` with a skeleton named as KOTOR's bodies name theirs,
    /// and its supermodel's clips (`body.supermodel`), which close its
    /// fingers. A body rigged on a KOTOR body in Blender is posed so. A body
    /// without a right hand node (`rhand`) holds no gun and is refused.
    pub fn with_body(
        &self,
        discovery: &vfs::Discovery,
        game: Game,
        body: &ModelIr,
    ) -> Result<Holder, String> {
        let hand = body
            .node_index(hooks::HANDS[0])
            .ok_or(format!("the body has no {} node", hooks::HANDS[0]))?;
        let resolver = crate::viewer::resolver(discovery, game, None)?;
        let mut cache = BTreeMap::new();
        let hold = crate::viewer::clip(&mut cache, &resolver, game, body, HANDS_CLIP)?
            .map_or_else(Vec::new, |clip| finger_hold(&clip));
        let rig = BodyRig::new(body, &self.ja.rig, hold);
        Ok(Holder {
            ja: Arc::clone(&self.ja),
            body: rig,
            scene: LoadedScene {
                name: body.name.clone(),
                models: vec![Placed::at(body.clone(), [0.0; 3])],
                ..LoadedScene::default()
            },
            hand,
        })
    }

    /// Each of the body's nodes, in its parent's space (position,
    /// rotation), with `gun` in its right hand held as `grip` and `stance`
    /// say. `place` puts the gun's model in the hand's space: the gun's
    /// origin is where the hand holds it.
    pub fn posed(
        &self,
        (gun, place): (&ModelIr, Mat4),
        (grip, stance): (Grip, Stance),
    ) -> Result<Vec<Place>, String> {
        let shape = GunShape::of(&placed_model(gun, place))
            .ok_or("the model has no triangles for a hand to hold")?;
        let (wield, blaster) = grip.wield();
        let lowered = stance.lowered();
        let release = if lowered { 0 } else { NEVER };
        let (ready, ..) = self::gun(wield);
        let legs = stance.legs();
        let ja = &self.ja;
        let step = |now| -> Result<Step, String> {
            Ok(Step {
                legs: ja.part(legs, 0, true)?,
                torso: ja.part(ready, 0, true)?,
                shooting: aimed(now, AIM_FROM, release),
            })
        };
        let end = match stance {
            Stance::Walking | Stance::Running => AIM_FROM + WALK_MS,
            _ => AIM_FROM + SETTLE_MS,
        };
        let pose = run(ja, (wield, true, 0..=end), step, |figure, now| {
            figure.pose(now as f64)
        })?
        .pop()
        .ok_or("no pose")?;
        // The gun aims at a point ahead of where its muzzle stands in JA's
        // pose alone. A KOTOR body faces +Y, its right +X.
        let (right, forward) = (Vec3::X, Vec3::Y);
        let mut off = Eased::default();
        let still =
            self.body
                .retargeter
                .pose(&pose, Vec3::ZERO, (&[], &[], &[]), (&mut off, 0.0), 0.0);
        let (at, turn) = globals(&self.body, &still, &[])[self.hand];
        let target = at + turn * shape.muzzle + forward * AHEAD;
        let handling = crate::weapons::handling(blaster);
        let (shot, now) = match stance {
            Stance::Shot => (Some(0.0), f64::from(handling.rise_ms)),
            _ => (None, 0.0),
        };
        let firing = Firing {
            wield: Some(wield),
            blasters: [Some(blaster), None],
            shots: Shots {
                last: [shot, None],
                before: [None; 2],
            },
            streak: Streak::default(),
            raise: if lowered { 0.0 } else { 1.0 },
            looked_through: false,
            alive: true,
        };
        let (push, turned) = match shot {
            Some(_) => (
                crate::recoil::push(&firing, 0, now),
                crate::recoil::turns(&firing, now),
            ),
            None => (Push::default(), Vec::new()),
        };
        let support = (wield == Wield::Rifle)
            .then_some(handling.support)
            .flatten();
        let aims = [aim(
            Side::Right,
            &shape,
            (target, firing.raise),
            push,
            support,
        )];
        let mut off = Eased::default();
        let globals = held_globals(
            &self.body,
            &pose,
            &aims,
            (&mut off, now as f32),
            (&turned, right),
        );
        // Back into each node's parent's space.
        let rest = &self.body.rest;
        Ok((0..globals.len())
            .map(|node| {
                let (at, turn) = globals[node];
                match rest[node].0 {
                    Some(parent) => {
                        let (p_at, p_turn) = globals[parent];
                        let back = p_turn.inverse();
                        (back * (at - p_at), (back * turn).normalize())
                    }
                    None => (at, turn),
                }
            })
            .collect())
    }
}

/// How far apart the frames of a motion are (sim ms): every fourth step.
pub const FRAME_MS: u64 = 32;
/// How long a body stands ready in its motion (sim ms).
const READY_MS: u64 = 2000;
/// How long before the aim is pressed an aimed motion begins, and how long
/// it holds the aim after the raise (sim ms).
const RAISE_LEAD_MS: u64 = 200;
const RAISE_HOLD_MS: u64 = 400;
/// How long a firing motion runs after its shot (sim ms).
const SHOT_MS: u64 = 700;

impl Stance {
    /// Whether the gun is held low, at the hip.
    fn lowered(self) -> bool {
        matches!(self, Stance::Ready | Stance::Walking | Stance::Running)
    }

    /// What the legs play.
    fn legs(self) -> Anim {
        match self {
            Stance::Walking => Anim::BOTH_WALK1,
            Stance::Running => Anim::BOTH_RUN1,
            _ => Anim::BOTH_STAND1,
        }
    }
}

impl Holder {
    /// The body's motion over time, holding `gun` as `grip` and `stance`
    /// say, as play moves it: each frame `FRAME_MS` apart, each node in its
    /// parent's space, as `posed` gives one. The frames run once through:
    /// - a walk or a run: one stride of the legs' clip, which loops;
    /// - standing ready: `READY_MS` of standing;
    /// - aiming: the raise from the hip, from `RAISE_LEAD_MS` before the
    ///   aim is pressed, then `RAISE_HOLD_MS` of holding it;
    /// - firing: a shot and its kick, `SHOT_MS` from the shot.
    pub fn motion(
        &self,
        (gun, place): (&ModelIr, Mat4),
        (grip, stance): (Grip, Stance),
    ) -> Result<Vec<Vec<Place>>, String> {
        let shape = GunShape::of(&placed_model(gun, place))
            .ok_or("the model has no triangles for a hand to hold")?;
        let (wield, blaster) = grip.wield();
        let lowered = stance.lowered();
        let release = if lowered { 0 } else { NEVER };
        let (ready, ..) = self::gun(wield);
        let legs = stance.legs();
        let ja = &self.ja;
        let settled = AIM_FROM + SETTLE_MS;
        let (from, to) = match stance {
            Stance::Walking | Stance::Running => {
                let sequence =
                    (ja.rig.sequences.get(legs.name())).ok_or(format!("no {}", legs.name()))?;
                let fps = u64::try_from(sequence.frames_per_second.max(1)).unwrap_or(20);
                let frames = u64::try_from(sequence.frame_count.max(1)).unwrap_or(1);
                let cycle = (frames * 1000 / fps).max(FRAME_MS);
                (settled, settled + cycle - FRAME_MS)
            }
            Stance::Ready => (settled, settled + READY_MS),
            Stance::Aimed => (AIM_FROM - RAISE_LEAD_MS, settled + RAISE_HOLD_MS),
            Stance::Shot => (settled, settled + SHOT_MS),
        };
        let step = |now| -> Result<Step, String> {
            Ok(Step {
                legs: ja.part(legs, 0, true)?,
                torso: ja.part(ready, 0, true)?,
                shooting: aimed(now, AIM_FROM, release),
            })
        };
        let kept: Vec<(u64, Vec<asset_ja::g2::Local>, f32)> =
            run(ja, (wield, true, 0..=to), step, |figure, now| {
                (now >= from && (now - from).is_multiple_of(FRAME_MS))
                    .then(|| (now, figure.pose(now as f64), figure.raise_share(now as f64)))
            })?
            .into_iter()
            .flatten()
            .collect();
        let (_, last, _) = kept.last().ok_or("no pose")?;
        // The gun aims at a point ahead of where its muzzle stands in JA's
        // last pose alone, the same for every frame.
        let (right, forward) = (Vec3::X, Vec3::Y);
        let mut off = Eased::default();
        let still =
            self.body
                .retargeter
                .pose(last, Vec3::ZERO, (&[], &[], &[]), (&mut off, 0.0), 0.0);
        let (at, turn) = globals(&self.body, &still, &[])[self.hand];
        let target = at + turn * shape.muzzle + forward * AHEAD;
        let handling = crate::weapons::handling(blaster);
        let support = (wield == Wield::Rifle)
            .then_some(handling.support)
            .flatten();
        let rest = &self.body.rest;
        // One ease for the whole motion, as play keeps one.
        let mut off = Eased::default();
        let mut frames = Vec::with_capacity(kept.len());
        for (now, pose, share) in &kept {
            let since_shot = (stance == Stance::Shot).then(|| (now - from) as f64);
            let raise = match stance {
                Stance::Aimed => *share,
                _ if lowered => 0.0,
                _ => 1.0,
            };
            let firing = Firing {
                wield: Some(wield),
                blasters: [Some(blaster), None],
                shots: Shots {
                    last: [since_shot.map(|_| 0.0), None],
                    before: [None; 2],
                },
                streak: Streak::default(),
                raise,
                looked_through: false,
                alive: true,
            };
            let (push, turned) = match since_shot {
                Some(since) => (
                    crate::recoil::push(&firing, 0, since),
                    crate::recoil::turns(&firing, since),
                ),
                None => (Push::default(), Vec::new()),
            };
            let aims = [aim(Side::Right, &shape, (target, raise), push, support)];
            let globals = held_globals(
                &self.body,
                pose,
                &aims,
                (&mut off, *now as f32),
                (&turned, right),
            );
            frames.push(
                (0..globals.len())
                    .map(|node| {
                        let (at, turn) = globals[node];
                        match rest[node].0 {
                            Some(parent) => {
                                let (p_at, p_turn) = globals[parent];
                                let back = p_turn.inverse();
                                (back * (at - p_at), (back * turn).normalize())
                            }
                            None => (at, turn),
                        }
                    })
                    .collect(),
            );
        }
        Ok(frames)
    }
}

/// `model` with `place` over every node's place in its space.
fn placed_model(model: &ModelIr, place: Mat4) -> ModelIr {
    let mut placed = model.clone();
    for node in &mut placed.nodes {
        let world = place * crate::scene::to_mat4(&node.world);
        let columns = world.to_cols_array_2d();
        for (column, values) in columns.iter().enumerate() {
            for (row, value) in values.iter().enumerate() {
                node.world[row][column] = *value;
            }
        }
    }
    placed
}
