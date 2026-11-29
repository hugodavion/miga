//! Combat state at one instant, used by the timeline engine (layer 7).
//!
//! Buff values in the data are guarded by named conditions and stack counts coming
//! from Genshin Optimizer (e.g. Furina's `burstFanfare`, Escoffier's `a4SkillBurstHit`).
//! Without a timeline, the whole engine answers them with the global assumptions
//! ("conditions on", "max stacks"). While a state is installed with [`with_state`],
//! each condition it names takes the value given for that instant instead; a
//! condition it does not name keeps the assumption and is reported as such.
//!
//! Owners: a character key for character buffs, "Wearer/ItemKey" for weapon and set
//! effects (the same weapon on two members is two different effects).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    /// (owner, condition) → 1/0 for on/off conditions, or the stack count.
    pub values: BTreeMap<(String, String), f64>,
    /// Trigger-limited buffs (owner, stat) that apply to the hit being evaluated.
    pub limited_on: BTreeSet<(String, String)>,
}

impl State {
    /// A stable key, to evaluate each distinct state once.
    pub fn signature(&self) -> String {
        let mut s = String::new();
        for ((o, c), v) in &self.values {
            s.push_str(&format!("{o}:{c}={v};"));
        }
        for (o, st) in &self.limited_on {
            s.push_str(&format!("L{o}:{st};"));
        }
        s
    }
}

thread_local! {
    static CURRENT: RefCell<Option<State>> = const { RefCell::new(None) };
    static FALLBACKS: RefCell<BTreeSet<(String, String)>> = const { RefCell::new(BTreeSet::new()) };
}

/// Runs `f` with `s` as the combat state, then restores the previous one.
pub fn with_state<R>(s: &State, f: impl FnOnce() -> R) -> R {
    let prev = CURRENT.with(|c| c.replace(Some(s.clone())));
    let r = f();
    CURRENT.with(|c| *c.borrow_mut() = prev);
    r
}

/// Value of a condition in the installed state. `None` when no state is installed
/// or the state does not name it (the caller then uses the global assumption).
pub fn lookup(owner: &str, cond: &str) -> Option<f64> {
    CURRENT.with(|c| {
        let c = c.borrow();
        let s = c.as_ref()?;
        let v = s
            .values
            .get(&(owner.to_string(), cond.to_string()))
            .copied();
        if v.is_none() {
            FALLBACKS.with(|f| {
                f.borrow_mut().insert((owner.to_string(), cond.to_string()));
            });
        }
        v
    })
}

/// Whether a trigger-limited buff applies in the installed state.
pub fn limited_active(owner: &str, stat: &str) -> bool {
    CURRENT.with(|c| {
        c.borrow().as_ref().is_some_and(|s| {
            s.limited_on
                .contains(&(owner.to_string(), stat.to_string()))
        })
    })
}

/// Conditions met while a state was installed but not named by it (they used the
/// global assumption). Clears the list.
pub fn take_fallbacks() -> BTreeSet<(String, String)> {
    FALLBACKS.with(|f| std::mem::take(&mut *f.borrow_mut()))
}
