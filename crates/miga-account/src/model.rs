//! Normalized account model used by every other module (audit, engine, optimizer).
//!
//! Keys stay as GOOD strings (`"Bennett"`, `"SkywardBlade"`): they are the identifiers
//! used by the generated game data, so no mapping table is needed. Whether a key is
//! known is decided later against `gamedata`, not here.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Slot {
    Flower,
    Plume,
    Sands,
    Goblet,
    Circlet,
}

impl Slot {
    pub const ALL: [Slot; 5] = [
        Slot::Flower,
        Slot::Plume,
        Slot::Sands,
        Slot::Goblet,
        Slot::Circlet,
    ];

    pub fn from_good(s: &str) -> Option<Slot> {
        Some(match s {
            "flower" => Slot::Flower,
            "plume" => Slot::Plume,
            "sands" => Slot::Sands,
            "goblet" => Slot::Goblet,
            "circlet" => Slot::Circlet,
            _ => return None,
        })
    }
}

/// Artifact stat keys defined by the GOOD format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum StatKey {
    Hp,
    HpPct,
    Atk,
    AtkPct,
    Def,
    DefPct,
    ElementalMastery,
    EnergyRecharge,
    CritRate,
    CritDmg,
    HealingBonus,
    PhysicalDmg,
    AnemoDmg,
    GeoDmg,
    ElectroDmg,
    DendroDmg,
    HydroDmg,
    PyroDmg,
    CryoDmg,
}

impl StatKey {
    pub fn from_good(s: &str) -> Option<StatKey> {
        use StatKey::*;
        Some(match s {
            "hp" => Hp,
            "hp_" => HpPct,
            "atk" => Atk,
            "atk_" => AtkPct,
            "def" => Def,
            "def_" => DefPct,
            "eleMas" => ElementalMastery,
            "enerRech_" => EnergyRecharge,
            "critRate_" => CritRate,
            "critDMG_" => CritDmg,
            "heal_" => HealingBonus,
            "physical_dmg_" => PhysicalDmg,
            "anemo_dmg_" => AnemoDmg,
            "geo_dmg_" => GeoDmg,
            "electro_dmg_" => ElectroDmg,
            "dendro_dmg_" => DendroDmg,
            "hydro_dmg_" => HydroDmg,
            "pyro_dmg_" => PyroDmg,
            "cryo_dmg_" => CryoDmg,
            _ => return None,
        })
    }

    pub fn good_key(self) -> &'static str {
        use StatKey::*;
        match self {
            Hp => "hp",
            HpPct => "hp_",
            Atk => "atk",
            AtkPct => "atk_",
            Def => "def",
            DefPct => "def_",
            ElementalMastery => "eleMas",
            EnergyRecharge => "enerRech_",
            CritRate => "critRate_",
            CritDmg => "critDMG_",
            HealingBonus => "heal_",
            PhysicalDmg => "physical_dmg_",
            AnemoDmg => "anemo_dmg_",
            GeoDmg => "geo_dmg_",
            ElectroDmg => "electro_dmg_",
            DendroDmg => "dendro_dmg_",
            HydroDmg => "hydro_dmg_",
            PyroDmg => "pyro_dmg_",
            CryoDmg => "cryo_dmg_",
        }
    }
}

impl fmt::Display for StatKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.good_key())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Talents {
    pub auto: u32,
    pub skill: u32,
    pub burst: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Character {
    pub key: String,
    pub level: u32,
    pub ascension: u32,
    pub constellation: u32,
    pub talents: Talents,
}

/// Index into [`Account::weapons`].
pub type WeaponId = usize;
/// Index into [`Account::artifacts`].
pub type ArtifactId = usize;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Weapon {
    pub key: String,
    pub level: u32,
    pub ascension: u32,
    pub refinement: u32,
    pub lock: bool,
    /// Resolved character key (Traveler alias already resolved), `None` if unequipped.
    pub equipped_by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Substat {
    pub key: StatKey,
    pub value: f64,
    pub initial_value: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Artifact {
    pub set_key: String,
    pub slot: Slot,
    pub level: u32,
    pub rarity: u32,
    pub main_stat: StatKey,
    pub substats: Vec<Substat>,
    pub unactivated_substats: Vec<Substat>,
    pub lock: bool,
    pub equipped_by: Option<String>,
}

/// Player-level information. Personal identifiers (UID, nickname, signature, birthday)
/// are deliberately never read into the model.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerInfo {
    pub adventure_rank: Option<u32>,
    pub world_level: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Account {
    pub source: String,
    pub characters: Vec<Character>,
    pub weapons: Vec<Weapon>,
    pub artifacts: Vec<Artifact>,
    pub materials: BTreeMap<String, i64>,
    pub player: PlayerInfo,
    /// Exporter extensions (resin, Abyss, Theater, saved teams…), when present.
    #[serde(default)]
    pub extras: crate::extras::Extras,
}

impl Account {
    pub fn character(&self, key: &str) -> Option<&Character> {
        self.characters.iter().find(|c| c.key == key)
    }

    pub fn weapon_of(&self, character_key: &str) -> Option<(WeaponId, &Weapon)> {
        self.weapons
            .iter()
            .enumerate()
            .find(|(_, w)| w.equipped_by.as_deref() == Some(character_key))
    }

    pub fn artifacts_of<'a>(
        &'a self,
        character_key: &'a str,
    ) -> impl Iterator<Item = (ArtifactId, &'a Artifact)> + 'a {
        self.artifacts
            .iter()
            .enumerate()
            .filter(move |(_, a)| a.equipped_by.as_deref() == Some(character_key))
    }

    /// Equipped set pieces of a character, as `(set_key, count)` sorted by count desc.
    pub fn equipped_sets(&self, character_key: &str) -> Vec<(String, usize)> {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for (_, a) in self.artifacts_of(character_key) {
            *counts.entry(a.set_key.clone()).or_default() += 1;
        }
        let mut v: Vec<_> = counts.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        v
    }
}
