//! Elemental gauge on one enemy: auras, decay, reactions and internal cooldown.
//!
//! Rules from the KeqingMains Theorycrafting Library, "Elemental Gauge Theory"
//! (https://library.keqingmains.com/combat-mechanics/elemental-effects/elemental-gauge-theory)
//! and "Internal Cooldown" (…/combat-mechanics/internal-cooldown):
//! - aura tax: an application of U units leaves an aura of 0.8 U;
//! - decay: seconds per unit D = 875 / (4 × 25U) + 25/8 (2U → 7.5 s per unit), set by
//!   the first application (Pyro: updated when the aura changes, since 3.0);
//! - same element again: the aura takes the new taxed gauge (KQM examples: 0.8U then
//!   2U gives 1.6U). When the new gauge is smaller the page is silent: the larger one
//!   is kept (documented in docs/DECISIONS.md);
//! - a trigger only removes units (it never leaves an aura of its own);
//! - unit modifiers: Overloaded and Superconduct 1×, strong Melt/Vaporize 2×,
//!   weak 0.5×, Swirl and Crystallize 0.5×; Electro-Charged: Hydro and Electro
//!   coexist and each tick (every second) removes 0.4U from both;
//! - Anemo and Geo never become auras.
//!
//! Not modelled (reported, never guessed): Dendro reactions (Quicken, Aggravate,
//! Spread, Bloom, Burning), Frozen, and triggers on two coexisting auras other
//! than Hydro/Electro refreshing Electro-Charged.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Ele {
    Pyro,
    Hydro,
    Electro,
    Cryo,
    Anemo,
    Geo,
    Dendro,
    Physical,
}

impl Ele {
    pub fn parse(s: &str) -> Option<Ele> {
        Some(match s.to_ascii_lowercase().as_str() {
            "pyro" => Ele::Pyro,
            "hydro" => Ele::Hydro,
            "electro" => Ele::Electro,
            "cryo" => Ele::Cryo,
            "anemo" => Ele::Anemo,
            "geo" => Ele::Geo,
            "dendro" => Ele::Dendro,
            "physical" => Ele::Physical,
            _ => return None,
        })
    }
    fn idx(self) -> Option<usize> {
        match self {
            Ele::Pyro => Some(0),
            Ele::Hydro => Some(1),
            Ele::Electro => Some(2),
            Ele::Cryo => Some(3),
            _ => None,
        }
    }
}

/// Seconds per gauge unit for an application of `units` (KQM formula).
pub fn seconds_per_unit(units: f64) -> f64 {
    875.0 / (4.0 * 25.0 * units) + 25.0 / 8.0
}

pub const AURA_TAX: f64 = 0.8;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Reaction {
    Vaporize {
        forward: bool,
    },
    Melt {
        forward: bool,
    },
    Overloaded,
    Superconduct,
    Swirl {
        aura: Ele,
    },
    Crystallize {
        aura: Ele,
    },
    ElectroCharged,
    /// A case these rules do not cover (Dendro, Frozen…): the caller must report it.
    Unsupported,
}

impl Reaction {
    /// Damage multiplier of an amplifying reaction (before Elemental Mastery).
    pub fn amplifying(&self) -> Option<f64> {
        match self {
            Reaction::Vaporize { forward } | Reaction::Melt { forward } => {
                Some(if *forward { 2.0 } else { 1.5 })
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Aura {
    gauge: f64,
    /// Units lost per second.
    rate: f64,
}

/// Auras on one enemy over time.
#[derive(Debug, Clone, Default)]
pub struct Gauge {
    auras: [Aura; 4],
    /// Time (seconds) the auras were last updated to.
    t: f64,
    /// Next Electro-Charged tick, while it lasts.
    ec_next: Option<f64>,
}

impl Gauge {
    pub fn aura(&self, e: Ele) -> f64 {
        e.idx().map(|i| self.auras[i].gauge).unwrap_or(0.0)
    }

    /// Advances to time `t`: decay, and Electro-Charged ticks (reported).
    pub fn advance(&mut self, t: f64) -> Vec<(f64, Reaction)> {
        let mut out = Vec::new();
        while let Some(n) = self.ec_next {
            if n > t {
                break;
            }
            self.decay_to(n);
            let (h, e) = (self.auras[1].gauge, self.auras[2].gauge);
            if h > 0.0 && e > 0.0 {
                self.auras[1].gauge = (h - 0.4).max(0.0);
                self.auras[2].gauge = (e - 0.4).max(0.0);
                out.push((n, Reaction::ElectroCharged));
                self.ec_next = Some(n + 1.0);
            } else {
                self.ec_next = None;
            }
        }
        self.decay_to(t);
        if self.auras[1].gauge <= 0.0 || self.auras[2].gauge <= 0.0 {
            self.ec_next = None;
        }
        out
    }

    fn decay_to(&mut self, t: f64) {
        let dt = (t - self.t).max(0.0);
        for a in &mut self.auras {
            a.gauge = (a.gauge - a.rate * dt).max(0.0);
        }
        self.t = self.t.max(t);
    }

    fn attach(&mut self, i: usize, units: f64, pyro_rate_update: bool) {
        let a = &mut self.auras[i];
        let new = AURA_TAX * units;
        if a.gauge <= 0.0 {
            a.rate = 1.0 / seconds_per_unit(units);
            a.gauge = new;
        } else {
            a.gauge = a.gauge.max(new);
            if pyro_rate_update {
                a.rate = 1.0 / seconds_per_unit(units);
            }
        }
    }

    /// Applies `units` of `e` at time `t` (an application that passed ICD). Returns
    /// the reaction it triggers, if any.
    pub fn apply(&mut self, e: Ele, units: f64, t: f64) -> Option<Reaction> {
        self.advance(t);
        let [p, h, el, c] = self.auras.map(|a| a.gauge > 0.0);
        let present = [p, h, el, c].iter().filter(|x| **x).count();
        let consume = |g: &mut Gauge, i: usize, k: f64| {
            g.auras[i].gauge = (g.auras[i].gauge - units * k).max(0.0);
        };
        match e {
            Ele::Physical => None,
            Ele::Dendro => Some(Reaction::Unsupported),
            Ele::Anemo | Ele::Geo => {
                if present > 1 {
                    return Some(Reaction::Unsupported);
                }
                let i = [p, h, el, c].iter().position(|x| *x)?;
                consume(self, i, 0.5);
                let aura = [Ele::Pyro, Ele::Hydro, Ele::Electro, Ele::Cryo][i];
                Some(if e == Ele::Anemo {
                    Reaction::Swirl { aura }
                } else {
                    Reaction::Crystallize { aura }
                })
            }
            _ => {
                let i = e.idx()?;
                // Electro-Charged pair: Hydro and Electro coexist.
                if (e == Ele::Hydro && el && !p && !c) || (e == Ele::Electro && h && !p && !c) {
                    self.attach(i, units, false);
                    let started = self.ec_next.is_none();
                    if started {
                        // First tick now: produced by the caller's next `advance(t)`,
                        // so that its damage is reported.
                        self.ec_next = Some(t);
                    }
                    return Some(Reaction::ElectroCharged);
                }
                if present == 0 || (present == 1 && self.auras[i].gauge > 0.0) {
                    self.attach(i, units, e == Ele::Pyro);
                    return None;
                }
                if present > 1 {
                    return Some(Reaction::Unsupported);
                }
                let j = [p, h, el, c].iter().position(|x| *x).unwrap_or(0);
                let aura = [Ele::Pyro, Ele::Hydro, Ele::Electro, Ele::Cryo][j];
                let (r, k) = match (e, aura) {
                    (Ele::Hydro, Ele::Pyro) => (Reaction::Vaporize { forward: true }, 2.0),
                    (Ele::Pyro, Ele::Hydro) => (Reaction::Vaporize { forward: false }, 0.5),
                    (Ele::Pyro, Ele::Cryo) => (Reaction::Melt { forward: true }, 2.0),
                    (Ele::Cryo, Ele::Pyro) => (Reaction::Melt { forward: false }, 0.5),
                    (Ele::Pyro, Ele::Electro) | (Ele::Electro, Ele::Pyro) => {
                        (Reaction::Overloaded, 1.0)
                    }
                    (Ele::Cryo, Ele::Electro) | (Ele::Electro, Ele::Cryo) => {
                        (Reaction::Superconduct, 1.0)
                    }
                    // Hydro + Cryo: Frozen (not modelled).
                    _ => return Some(Reaction::Unsupported),
                };
                consume(self, j, k);
                Some(r)
            }
        }
    }
}

/// Internal cooldown of one character for one ICD tag, on one enemy (KQM: "a hit can
/// apply an Element once every 3 hits or once every 2.5 seconds"; the timer resets
/// the hit count, the hit count does not reset the timer). Group tables (reset
/// timer, application sequence) come from `gamedata/icd.json`.
#[derive(Debug, Clone, Default)]
pub struct Icd {
    start: Option<f64>,
    count: usize,
}

impl Icd {
    /// Whether a hit at `t` (seconds) applies its element; `reset_s` and `sequence`
    /// describe the ICD group.
    pub fn hit(&mut self, t: f64, reset_s: f64, sequence: &[f64]) -> bool {
        if self.start.is_none_or(|s| t - s >= reset_s) {
            self.start = Some(t);
            self.count = 0;
        }
        let applies = sequence.get(self.count).copied().unwrap_or(0.0) > 0.0;
        self.count += 1;
        applies
    }
}
