//! Layer 3: damage of a single hit, from a base kit (`gamedata/kits.json`), the
//! character's talent levels and final stats, against a configurable enemy.
//!
//! Formula (standard): (Σ multiplier × scaling stat) × (1 + DMG bonus) × crit factor
//! × DEF multiplier × RES multiplier. Reactions, team buffs and conditional passives
//! are not applied here: results state those assumptions.

use crate::reactions::{def_multiplier, res_multiplier};
use crate::stats::FinalStats;
use miga_account::model::Character;
use miga_gamedata::{GameData, WeaponType};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HitPart {
    pub stat: String,
    pub talent: String,
    pub index: usize,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KitHit {
    pub id: String,
    pub parts: Vec<HitPart>,
    /// normal, charged, plunging, skill, burst
    #[serde(rename = "move")]
    pub move_: String,
    pub ele: Option<String>,
    /// Only exists under a condition (infusion, constellation, state).
    #[serde(default)]
    pub conditional: bool,
    /// Upstream applies an extra multiplier we do not model yet.
    #[serde(default)]
    pub extra_multiplier: bool,
    /// Lunar/Stellar-based hit: mechanic not verified.
    #[serde(default)]
    pub unverified_mechanic: bool,
    /// Number of damage instances one use of this attack lands (e.g. "×2").
    #[serde(default = "one")]
    pub multi: u32,
}

fn one() -> u32 {
    1
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Kit {
    pub hits: Vec<KitHit>,
    #[serde(default)]
    pub unresolved: Vec<serde_json::Value>,
    /// Constellation number ("3", "5") → talent that gains +3 levels.
    #[serde(default)]
    pub constellation_talent_boosts: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct KitFile {
    characters: BTreeMap<String, Kit>,
}

pub fn kits() -> &'static BTreeMap<String, Kit> {
    static K: OnceLock<BTreeMap<String, Kit>> = OnceLock::new();
    K.get_or_init(|| {
        let f: KitFile = serde_json::from_str(include_str!("../../../gamedata/kits.json"))
            .expect("kits.json is valid");
        f.characters
    })
}

/// Enemy used for a calculation. Default: level 100, 10 % RES everywhere, no
/// DEF reduction (a common reference target; always shown to the player).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Enemy {
    pub level: u32,
    pub res: f64,
    pub def_reduction: f64,
    pub def_ignore: f64,
}

impl Default for Enemy {
    fn default() -> Self {
        Enemy {
            level: 100,
            res: 0.1,
            def_reduction: 0.0,
            def_ignore: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HitDamage {
    pub id: String,
    #[serde(rename = "move")]
    pub move_: String,
    pub element: String,
    /// Talent multipliers used (fractions), one per scaling part.
    pub multipliers: Vec<(String, f64)>,
    pub non_crit: f64,
    pub crit: f64,
    pub average: f64,
    pub conditional: bool,
    /// Some upstream multiplier is not modelled: the number is a lower bound.
    pub partial: bool,
    pub unverified_mechanic: bool,
    /// Instances per use (damage figures above are per instance).
    pub multi: u32,
}

/// Talent levels after constellation boosts (+3 at C3/C5 on the listed talent).
pub fn effective_talents(ch: &Character, kit: Option<&Kit>) -> BTreeMap<&'static str, u32> {
    let mut t = BTreeMap::from([
        ("auto", ch.talents.auto),
        ("skill", ch.talents.skill),
        ("burst", ch.talents.burst),
    ]);
    if let Some(k) = kit {
        for (c, talent) in &k.constellation_talent_boosts {
            let needed: u32 = c.parse().unwrap_or(99);
            if ch.constellation >= needed {
                if let Some(v) = t.get_mut(talent.as_str()) {
                    *v += 3;
                }
            }
        }
    }
    t
}

fn hit_element(hit: &KitHit, gd: &GameData, ch: &Character) -> String {
    if let Some(e) = &hit.ele {
        return e.clone();
    }
    let cd = gd.character(&ch.key);
    let own = cd
        .and_then(|c| c.element)
        .map(|e| e.name().to_string())
        .unwrap_or_else(|| "physical".into());
    match hit.move_.as_str() {
        "skill" | "burst" => own,
        _ if cd.is_some_and(|c| c.weapon_type == WeaponType::Catalyst) => own,
        _ => "physical".into(),
    }
}

/// Reaction applied to every hit of a matching element (simplification: real
/// rotations alternate reacting and non-reacting hits; always stated in the UI).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReactionMode {
    Vaporize,
    Melt,
    Aggravate,
    Spread,
}

/// Situation of a hit beyond the attacker's stats.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HitContext {
    pub enemy: Enemy,
    /// RES change per element from debuffs (negative = shred), added to `enemy.res`.
    pub res_change: BTreeMap<String, f64>,
    pub reaction: Option<ReactionMode>,
}

/// Every resolvable hit of the character, with the given final stats.
pub fn character_hits(
    gd: &GameData,
    ch: &Character,
    stats: &FinalStats,
    enemy: Enemy,
) -> Vec<HitDamage> {
    character_hits_in(
        gd,
        ch,
        stats,
        &HitContext {
            enemy,
            ..Default::default()
        },
    )
}

/// Same, in a team situation (enemy debuffs, reaction).
pub fn character_hits_in(
    gd: &GameData,
    ch: &Character,
    stats: &FinalStats,
    ctx: &HitContext,
) -> Vec<HitDamage> {
    use crate::reactions::{em_bonus_additive, em_bonus_amplifying, level_multiplier};
    let enemy = ctx.enemy;
    let Some(kit) = kits().get(&ch.key) else {
        return vec![];
    };
    let Some(cd) = gd.character(&ch.key) else {
        return vec![];
    };
    let levels = effective_talents(ch, Some(kit));
    let get = |k: &str| stats.totals.get(k).copied().unwrap_or(0.0);
    let def_red = (enemy.def_reduction + get("enemyDefRed_")).min(0.9);
    let def_m = def_multiplier(
        ch.level,
        enemy.level,
        def_red,
        enemy.def_ignore + get("enemyDefIgn_"),
    );
    let em = get("eleMas");

    kit.hits
        .iter()
        .filter_map(|h| {
            let mut base = 0.0;
            let mut multipliers = Vec::new();
            for p in &h.parts {
                let row = cd.skill_params.get(&p.talent)?.get(p.index)?.as_array()?;
                let lvl = levels.get(p.talent.as_str()).copied().unwrap_or(1).max(1) as usize;
                let m = row.get(lvl - 1).or_else(|| row.first())?.as_f64()?;
                multipliers.push((p.stat.clone(), m));
                base += m * get(&p.stat);
            }
            let element = hit_element(h, gd, ch);
            // Flat damage increases (e.g. Faruzan, Xilonen, Escoffier buffs).
            base += get(&format!("{}_dmgInc", h.move_))
                + get(&format!("{element}_dmgInc"))
                + get("all_dmgInc");
            let mut amp = 1.0;
            match (ctx.reaction, element.as_str()) {
                (Some(ReactionMode::Vaporize), "hydro") => {
                    amp = 2.0 * (1.0 + em_bonus_amplifying(em) + get("vaporize_dmg_"))
                }
                (Some(ReactionMode::Vaporize), "pyro") => {
                    amp = 1.5 * (1.0 + em_bonus_amplifying(em) + get("vaporize_dmg_"))
                }
                (Some(ReactionMode::Melt), "pyro") => {
                    amp = 2.0 * (1.0 + em_bonus_amplifying(em) + get("melt_dmg_"))
                }
                (Some(ReactionMode::Melt), "cryo") => {
                    amp = 1.5 * (1.0 + em_bonus_amplifying(em) + get("melt_dmg_"))
                }
                (Some(ReactionMode::Aggravate), "electro") => {
                    base += 1.15
                        * level_multiplier(ch.level)
                        * (1.0 + em_bonus_additive(em) + get("aggravate_dmg_"))
                }
                (Some(ReactionMode::Spread), "dendro") => {
                    base += 1.25
                        * level_multiplier(ch.level)
                        * (1.0 + em_bonus_additive(em) + get("spread_dmg_"))
                }
                _ => {}
            }
            let res = enemy.res + ctx.res_change.get(&element).copied().unwrap_or(0.0);
            let res_m = res_multiplier(res);
            let bonus = get(&format!("{element}_dmg_"))
                + get(&format!("{}_dmg_", h.move_))
                + get("all_dmg_");
            // Move- or element-specific CRIT adds to the base.
            let cr = (get("critRate_")
                + get(&format!("{}_critRate_", h.move_))
                + get(&format!("{element}_critRate_")))
            .clamp(0.0, 1.0);
            let cdmg = get("critDMG_")
                + get(&format!("{}_critDMG_", h.move_))
                + get(&format!("{element}_critDMG_"));
            let non_crit = base * (1.0 + bonus) * def_m * res_m * amp;
            Some(HitDamage {
                id: h.id.clone(),
                move_: h.move_.clone(),
                element,
                multipliers,
                non_crit,
                crit: non_crit * (1.0 + cdmg),
                average: non_crit * (1.0 + cr * cdmg),
                conditional: h.conditional,
                partial: h.extra_multiplier,
                unverified_mechanic: h.unverified_mechanic,
                multi: h.multi,
            })
        })
        .collect()
}
