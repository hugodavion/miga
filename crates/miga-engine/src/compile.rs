//! Rotation compiler: community notation → timeline of damage instances.
//!
//! Works for any team: it only uses per-character data (`gamedata/actions.json`,
//! measured frames; `gamedata/manual/mechanics.json`, summons). Notation, as in
//! community guides: segments separated by ">", each starting with a character,
//! then tokens: N1…N9 (normal chain up to that hit), C or CA (charged), E / tE
//! (skill, tap), Q (burst), D (dash), W<frames> (wait). Glued tokens are accepted
//! ("N5Q", "ED"). Alternatives such as "(C/CD)" are refused: the player chooses.
//!
//! Timing rules (gcsim, cited facts): an action starts when the previous one can be
//! cancelled into it (its cancel frame for that action type, or its full animation);
//! a swap starts at the previous action's swap-cancel frame, at least 60 frames
//! after the previous swap, and the next character acts `swap_delay` frames later
//! (1 by default: a gcsim setting, shown as an assumption).

use crate::rotation::summons;
use crate::timeline::{TimedHit, Timeline, TriggerBuff, Window};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Frames between two swaps (gcsim pkg/core/player/player.go, SwapCDFrames).
pub const SWAP_CD_FRAMES: f64 = 60.0;

#[derive(Debug, Clone, Deserialize)]
pub struct ActionHit {
    pub frame: f64,
    pub hit: String,
    #[serde(default)]
    pub app: Option<crate::timeline::App>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Token {
    #[serde(default)]
    pub cancels: BTreeMap<String, f64>,
    #[serde(default)]
    pub hits: Vec<ActionHit>,
    #[serde(default)]
    pub enter_state: Option<String>,
}

impl Token {
    /// Frames from the start of this action until `next` can start.
    fn until(&self, next: &str) -> f64 {
        self.cancels
            .get(next)
            .or_else(|| self.cancels.get("default"))
            .copied()
            .unwrap_or(0.0)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    #[serde(default)]
    pub chain: Vec<Token>,
    #[serde(default)]
    pub tokens: BTreeMap<String, Token>,
    #[serde(default)]
    pub leave_on: Vec<String>,
    /// Element forced on this character's attacks while in the state.
    #[serde(default)]
    pub infusion: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CharActions {
    #[serde(default)]
    pub tokens: BTreeMap<String, Token>,
    #[serde(default)]
    pub chains: BTreeMap<String, Vec<Token>>,
    #[serde(default)]
    pub states: BTreeMap<String, State>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionsFile {
    pub characters: BTreeMap<String, CharActions>,
    /// Summon key → hit → element application.
    #[serde(default)]
    pub summon_apps: BTreeMap<String, BTreeMap<String, crate::timeline::App>>,
    #[serde(default)]
    pub icd_groups: BTreeMap<String, crate::timeline::IcdGroup>,
}

pub fn actions_file() -> &'static ActionsFile {
    static A: OnceLock<ActionsFile> = OnceLock::new();
    A.get_or_init(|| {
        serde_json::from_str(include_str!("../../../gamedata/actions.json"))
            .expect("actions.json is valid")
    })
}

pub fn actions() -> &'static BTreeMap<String, CharActions> {
    &actions_file().characters
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Act {
    Normal { upto: usize },
    Charged,
    Skill,
    Burst,
    Dash,
    Wait { frames: f64 },
}

impl Act {
    /// Action type name used in cancel tables.
    fn kind(&self) -> &'static str {
        match self {
            Act::Normal { .. } => "attack",
            Act::Charged => "charge",
            Act::Skill => "skill",
            Act::Burst => "burst",
            Act::Dash => "dash",
            Act::Wait { .. } => "walk",
        }
    }
    fn token(&self) -> &'static str {
        match self {
            Act::Normal { .. } => "N",
            Act::Charged => "C",
            Act::Skill => "E",
            Act::Burst => "Q",
            Act::Dash => "D",
            Act::Wait { .. } => "W",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanStep {
    pub character: String,
    pub act: Act,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CompileError {
    UnknownCharacter(String),
    NotInTeam(String),
    UnknownToken(String),
    Alternative(String),
    /// No measured frames for this action of this character.
    NoFrames {
        character: String,
        token: String,
    },
}

/// Parses community notation. `names` maps lowercase names (keys, FR/EN names,
/// without spaces) to character keys.
pub fn parse(text: &str, names: &BTreeMap<String, String>) -> Result<Vec<PlanStep>, CompileError> {
    let mut out = Vec::new();
    for seg in text.split('>') {
        let seg = seg.trim();
        if seg.is_empty() {
            continue;
        }
        if seg.contains('(') || seg.contains('/') {
            return Err(CompileError::Alternative(seg.to_string()));
        }
        let mut words = seg.split_whitespace();
        let who = words.next().unwrap_or_default();
        let key = names
            .get(&who.to_lowercase())
            .cloned()
            .ok_or_else(|| CompileError::UnknownCharacter(who.to_string()))?;
        for w in words {
            let mut rest = w;
            while !rest.is_empty() {
                let (act, n) =
                    next_token(rest).ok_or_else(|| CompileError::UnknownToken(rest.to_string()))?;
                out.push(PlanStep {
                    character: key.clone(),
                    act,
                });
                rest = &rest[n..];
            }
        }
    }
    Ok(out)
}

fn next_token(s: &str) -> Option<(Act, usize)> {
    let b = s.as_bytes();
    let digits = |from: usize| {
        let mut i = from;
        while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
            i += 1;
        }
        i
    };
    match b.first()? {
        b'N' => {
            let e = digits(1);
            let n: usize = s.get(1..e)?.parse().ok()?;
            (n > 0).then_some((Act::Normal { upto: n }, e))
        }
        b'W' => {
            let e = digits(1);
            Some((
                Act::Wait {
                    frames: s.get(1..e)?.parse().ok()?,
                },
                e,
            ))
        }
        b'C' if s.starts_with("CA") => Some((Act::Charged, 2)),
        b'C' => Some((Act::Charged, 1)),
        b't' if s.starts_with("tE") => Some((Act::Skill, 2)),
        b'E' => Some((Act::Skill, 1)),
        b'Q' => Some((Act::Burst, 1)),
        b'D' => Some((Act::Dash, 1)),
        _ => None,
    }
}

/// One action placed on the timeline (for display and checks).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Placed {
    pub character: String,
    pub token: String,
    pub start: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Compiled {
    pub timeline: Timeline,
    pub placed: Vec<Placed>,
    /// Frame at which the last action can be followed by anything.
    pub end: f64,
    /// Assumptions made by the window rules used (shown to the player).
    pub assumptions: Vec<crate::rotation::Localized>,
    /// Rules that could not be applied (e.g. a duration that depends on the level).
    pub unresolved_rules: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// Frames between a swap input and the next character acting (gcsim default 1).
    pub swap_delay: f64,
    /// Rotation length in frames for steady-state summon counting; None = end of the
    /// last action.
    pub duration: Option<f64>,
    pub constellation_of: fn(&str) -> u32,
    /// Simulate the elemental gauge (actual reaction of each hit).
    pub gauge: bool,
}

fn c0(_: &str) -> u32 {
    0
}

impl Default for Options {
    fn default() -> Self {
        Options {
            swap_delay: 1.0,
            duration: None,
            constellation_of: c0,
            gauge: false,
        }
    }
}

/// Builds the timeline of a plan.
pub fn compile(team: &[String], plan: &[PlanStep], opt: Options) -> Result<Compiled, CompileError> {
    let all = actions();
    let mut hits: Vec<TimedHit> = Vec::new();
    let mut placed = Vec::new();
    // (character, "skill"/"burst", frame, state the character was in)
    let mut casts: Vec<Cast> = Vec::new();
    let mut active: Option<String> = None;
    let mut state: BTreeMap<String, String> = BTreeMap::new();
    // When the previous action started, and the token that can be cancelled.
    let mut prev: Option<(f64, Token)> = None;
    let mut last_swap: Option<f64> = None;
    let mut t = 0.0;
    // Who is on the field from which frame: (character, from).
    let mut on_field: Vec<(String, f64)> = Vec::new();

    for st in plan {
        if !team.contains(&st.character) {
            return Err(CompileError::NotInTeam(st.character.clone()));
        }
        let ca = all
            .get(&st.character)
            .ok_or_else(|| CompileError::NoFrames {
                character: st.character.clone(),
                token: "*".into(),
            })?;
        // Swap when another character acts.
        if active.as_deref() != Some(st.character.as_str()) {
            if let Some((ps, pt)) = &prev {
                let mut at = ps + pt.until("swap");
                if let Some(ls) = last_swap {
                    at = at.max(ls + SWAP_CD_FRAMES);
                }
                last_swap = Some(at);
                t = at + opt.swap_delay;
                if let Some(a) = &active
                    && let Some(s) = state.get(a)
                    && ca_state(all, a, s).is_some_and(|x| x.leave_on.iter().any(|l| l == "swap"))
                {
                    state.remove(a);
                }
                placed.push(Placed {
                    character: st.character.clone(),
                    token: "swap".into(),
                    start: at,
                });
            }
            active = Some(st.character.clone());
            on_field.push((st.character.clone(), t));
            prev = None;
        }
        let in_state = state.get(&st.character).and_then(|s| ca.states.get(s));
        let no_frames = || CompileError::NoFrames {
            character: st.character.clone(),
            token: st.act.token().into(),
        };
        // Start of this action: when the previous one can be cancelled into it.
        let kind = st.act.kind();
        if let Some((ps, pt)) = &prev {
            t = ps + pt.until(kind);
        }
        match &st.act {
            Act::Wait { frames } => {
                placed.push(Placed {
                    character: st.character.clone(),
                    token: format!("W{frames}"),
                    start: t,
                });
                t += frames;
                prev = Some((
                    t,
                    Token {
                        cancels: BTreeMap::new(),
                        hits: vec![],
                        enter_state: None,
                    },
                ));
                continue;
            }
            Act::Normal { upto } => {
                let chain = in_state
                    .map(|s| &s.chain)
                    .filter(|c| !c.is_empty())
                    .or_else(|| ca.chains.get("normal"))
                    .ok_or_else(no_frames)?;
                if *upto > chain.len() {
                    return Err(no_frames());
                }
                let mut s = t;
                for (i, step) in chain.iter().take(*upto).enumerate() {
                    for h in &step.hits {
                        hits.push(TimedHit {
                            frame: s + h.frame,
                            character: st.character.clone(),
                            hit: h.hit.clone(),
                            factor: None,
                            app: infuse(h.app.clone(), in_state),
                        });
                    }
                    placed.push(Placed {
                        character: st.character.clone(),
                        token: format!("N{}", i + 1),
                        start: s,
                    });
                    if i + 1 < *upto {
                        s += step.until("attack");
                    } else {
                        prev = Some((s, step.clone()));
                    }
                }
            }
            act => {
                let key = act.token();
                let tok = in_state
                    .and_then(|s| s.tokens.get(key))
                    .or_else(|| ca.tokens.get(key))
                    .ok_or_else(no_frames)?;
                for h in &tok.hits {
                    hits.push(TimedHit {
                        frame: t + h.frame,
                        character: st.character.clone(),
                        hit: h.hit.clone(),
                        factor: None,
                        app: infuse(h.app.clone(), in_state),
                    });
                }
                placed.push(Placed {
                    character: st.character.clone(),
                    token: key.into(),
                    start: t,
                });
                if matches!(act, Act::Skill) {
                    casts.push((
                        st.character.clone(),
                        "skill",
                        t,
                        state.get(&st.character).cloned(),
                    ));
                } else if matches!(act, Act::Dash | Act::Charged) {
                    let k = if matches!(act, Act::Dash) {
                        "dash"
                    } else {
                        "charged"
                    };
                    casts.push((
                        st.character.clone(),
                        k,
                        t,
                        state.get(&st.character).cloned(),
                    ));
                } else if matches!(act, Act::Burst) {
                    casts.push((
                        st.character.clone(),
                        "burst",
                        t,
                        state.get(&st.character).cloned(),
                    ));
                }
                if let Some(s) = &tok.enter_state {
                    state.insert(st.character.clone(), s.clone());
                }
                prev = Some((t, tok.clone()));
            }
        }
    }
    let end = prev
        .as_ref()
        .map(|(s, tk)| s + tk.until("default"))
        .unwrap_or(t);
    let duration = opt.duration.unwrap_or(end);

    // Summons: each cast schedules its summon's hits. A summon replaced on recast
    // stops at the next cast of the same summon (in the next rotation at the latest:
    // cast + duration, steady state); otherwise all its hits count.
    for (key, s) in summons() {
        if !team.contains(&s.character) {
            continue;
        }
        let mine: Vec<f64> = casts
            .iter()
            .filter(|(c, k, _, _)| *c == s.character && *k == s.cast)
            .map(|(_, _, f, _)| *f)
            .collect();
        for (i, &cast) in mine.iter().enumerate() {
            let stop = if s.replaced_on_recast {
                Some(mine.get(i + 1).copied().unwrap_or(cast + duration) - cast)
            } else {
                None
            };
            for (hit, h) in &s.hits {
                let n = crate::rotation::hits_per_cast(
                    s,
                    h,
                    (opt.constellation_of)(&s.character),
                    stop,
                );
                for k in 0..n {
                    let f = if !h.hit_frames.is_empty() {
                        h.hit_frames[k as usize]
                    } else {
                        h.first_hit_frame.unwrap_or(0.0)
                            + (h.interval_frames.unwrap_or(0.0) * k as f64).ceil()
                    };
                    hits.push(TimedHit {
                        frame: cast + f,
                        character: s.character.clone(),
                        hit: hit.clone(),
                        factor: None,
                        app: actions_file()
                            .summon_apps
                            .get(key)
                            .and_then(|m| m.get(hit))
                            .cloned(),
                    });
                }
            }
        }
    }
    hits.sort_by(|a, b| a.frame.total_cmp(&b.frame));
    // On-field spans; in steady state the last character stays until the rotation
    // loops back to the first.
    let mut active_spans = Vec::new();
    for (i, (c, from)) in on_field.iter().enumerate() {
        let to = on_field
            .get(i + 1)
            .map(|x| x.1)
            .unwrap_or(duration.max(end));
        active_spans.push(crate::timeline::ActiveSpan {
            character: c.clone(),
            start: *from,
            end: to,
        });
    }
    let applied = apply_rules(team, &casts, &hits, &active_spans);
    Ok(Compiled {
        timeline: Timeline {
            duration_frames: duration,
            hits,
            windows: applied.windows,
            trigger_buffs: applied.triggers,
            declared: applied.declared,
            gauge: opt.gauge,
            active: active_spans,
        },
        placed,
        end,
        assumptions: applied.assumptions,
        unresolved_rules: applied.unresolved,
    })
}

// --- buff windows ---------------------------------------------------------------

type Cast = (String, &'static str, f64, Option<String>);

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowRule {
    pub owner: String,
    pub cond: String,
    pub by: String,
    /// "cast" or "hit".
    pub on: String,
    /// For "cast": skill, burst or skillOrBurst.
    #[serde(default)]
    pub what: Option<String>,
    /// For "hit": moves whose hits (re)start the window.
    #[serde(default)]
    pub moves: Vec<String>,
    #[serde(default)]
    pub duration_s: Option<f64>,
    /// "assumption": inside the window the global assumption applies.
    #[serde(default)]
    pub value: Option<serde_json::Value>,
    #[serde(default)]
    pub assumption: Option<crate::rotation::Localized>,
    /// Only the character on the field benefits.
    #[serde(default)]
    pub active_only: bool,
    /// The window starts this long after the trigger (seconds, resolved like the
    /// duration), e.g. "when Musou Isshin expires".
    #[serde(default)]
    pub delay_s: Option<f64>,
    /// Stacks that grow while the window lasts: +1 every `every_s`, up to `max`.
    #[serde(default)]
    pub ramp: Option<Ramp>,
    /// The window ends when `by` leaves the field (e.g. Paramita Papilio).
    #[serde(default)]
    pub ends_on_swap: bool,
    /// The window starts when the windows of this rule ("Owner:cond") end.
    #[serde(default)]
    pub starts_at_end_of: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TriggerRule {
    pub owner: String,
    pub stat: String,
    pub what: String,
    #[serde(default)]
    pub in_state: Option<String>,
    pub duration_s: f64,
    pub triggers: u32,
    pub icd_frames: f64,
    pub moves: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowFile {
    pub rules: BTreeMap<String, WindowRule>,
    #[serde(default)]
    pub trigger_buffs: BTreeMap<String, TriggerRule>,
}

pub fn window_rules() -> &'static WindowFile {
    static W: OnceLock<WindowFile> = OnceLock::new();
    W.get_or_init(|| {
        serde_json::from_str(include_str!("../../../gamedata/windows.json"))
            .expect("windows.json is valid")
    })
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ramp {
    pub every_s: f64,
    pub max: f64,
}

fn what_matches(what: &str, kind: &str) -> bool {
    what == kind || (what == "skillOrBurst" && (kind == "skill" || kind == "burst"))
}

/// Duration (seconds) of a rule, resolved by tools/build-windows.mjs (quoted from
/// the game text, or read from Genshin Optimizer's named talent table).
pub fn rule_duration(r: &WindowRule) -> Option<f64> {
    r.duration_s
}

struct Applied {
    declared: Vec<(String, String)>,
    windows: Vec<Window>,
    triggers: Vec<TriggerBuff>,
    assumptions: Vec<crate::rotation::Localized>,
    unresolved: Vec<String>,
}

fn apply_rules(
    team: &[String],
    casts: &[Cast],
    hits: &[TimedHit],
    active: &[crate::timeline::ActiveSpan],
) -> Applied {
    let f = window_rules();
    let mut out = Applied {
        declared: vec![],
        windows: vec![],
        triggers: vec![],
        assumptions: vec![],
        unresolved: vec![],
    };
    // Rules that start when another window ends are applied after it.
    let mut ordered: Vec<_> = f.rules.iter().collect();
    ordered.sort_by_key(|(_, r)| r.starts_at_end_of.is_some());
    let mut ends: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for (key, r) in ordered {
        if !team.contains(&r.by) || !team.contains(&r.owner) {
            continue;
        }
        let Some(dur) = rule_duration(r) else {
            out.unresolved.push(key.clone());
            continue;
        };
        let delay = r.delay_s.unwrap_or(0.0);
        // Ruled here: off wherever no window covers it.
        out.declared.push((r.owner.clone(), r.cond.clone()));
        let assumed = r.value.as_ref().and_then(|v| v.as_str()) == Some("assumption");
        let mut starts = Vec::new();
        match r.on.as_str() {
            _ if r.starts_at_end_of.is_some() => {
                let of = r.starts_at_end_of.as_deref().unwrap_or_default();
                starts.extend(ends.get(of).cloned().unwrap_or_default());
            }
            "cast" => {
                let what = r.what.as_deref().unwrap_or("");
                for (c, k, t, _) in casts {
                    if *c == r.by && what_matches(what, k) {
                        starts.push(*t);
                    }
                }
            }
            "hit" => {
                for h in hits.iter().filter(|h| h.character == r.by) {
                    let mv = crate::damage::kits()
                        .get(&h.character)
                        .and_then(|k| k.hits.iter().find(|x| x.id == h.hit))
                        .map(|x| x.move_.as_str());
                    if mv.is_some_and(|m| r.moves.iter().any(|x| x == m)) {
                        // Applied by the hit: covers the following instances.
                        starts.push(h.frame + 1e-3);
                    }
                }
            }
            _ => {
                out.unresolved.push(key.clone());
                continue;
            }
        }
        for start in starts {
            let (from, mut to) = (start + delay * 60.0, start + (delay + dur) * 60.0);
            // A state that ends when its owner leaves the field.
            if r.ends_on_swap
                && let Some(a) = active
                    .iter()
                    .find(|a| a.character == r.by && a.start <= from && from < a.end)
            {
                to = to.min(a.end);
            }
            ends.entry(key.clone()).or_default().push(to);
            let mut push = |s: f64, e: f64, v: f64| {
                out.windows.push(Window {
                    owner: r.owner.clone(),
                    cond: r.cond.clone(),
                    start: s,
                    end: e,
                    value: v,
                    assumed,
                    active_only: r.active_only,
                })
            };
            match &r.ramp {
                // Stack k holds from k steps after the start; the last one to the end.
                Some(rp) if rp.every_s > 0.0 => {
                    let step = rp.every_s * 60.0;
                    let mut k = 0.0;
                    while from + k * step < to {
                        let e = if k >= rp.max {
                            to
                        } else {
                            (from + (k + 1.0) * step).min(to)
                        };
                        push(from + k * step, e, k.min(rp.max));
                        if k >= rp.max {
                            break;
                        }
                        k += 1.0;
                    }
                }
                _ => push(from, to, 1.0),
            }
        }
        if let Some(a) = &r.assumption {
            out.assumptions.push(a.clone());
        }
    }
    for t in f.trigger_buffs.values() {
        if !team.contains(&t.owner) {
            continue;
        }
        for (c, k, at, st) in casts {
            if *c == t.owner
                && what_matches(&t.what, k)
                && (t.in_state.is_none() || t.in_state == *st)
            {
                out.triggers.push(TriggerBuff {
                    owner: t.owner.clone(),
                    stat: t.stat.clone(),
                    start: *at,
                    end: at + t.duration_s * 60.0,
                    triggers: t.triggers,
                    icd_frames: t.icd_frames,
                    moves: t.moves.clone(),
                });
            }
        }
    }
    out
}

fn ca_state<'a>(all: &'a BTreeMap<String, CharActions>, ch: &str, s: &str) -> Option<&'a State> {
    all.get(ch)?.states.get(s)
}

/// Applies a state's forced element to an instance's application.
fn infuse(
    app: Option<crate::timeline::App>,
    state: Option<&State>,
) -> Option<crate::timeline::App> {
    let inf = state.and_then(|s| s.infusion.clone());
    app.map(|mut a| {
        if let Some(e) = inf {
            a.element = e;
        }
        a
    })
}
