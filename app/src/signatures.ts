// Canonical 5★ signature weapon for each 5★ character (GOOD keys verified against gamedata.json).
// Used to display standard community notation: C0R1 (wearing signature R1) vs C0R0 (without signature).
export const SIGNATURE_WEAPONS: Record<string, string> = {
  Alhaitham: "LightOfFoliarIncision",
  AratakiItto: "RedhornStonethresher",
  Arlecchino: "CrimsonMoonsSemblance",
  Baizhu: "JadefallsSplendor",
  Chasca: "AstralVulturesCrimsonPlumage",
  Chiori: "UrakuMisugiri",
  Citlali: "StarcallersWatch",
  Clorinde: "Absolution",
  Columbina: "NocturnesCurtainCall",
  Cyno: "StaffOfTheScarletSands",
  Dehya: "BeaconOfTheReedSea",
  Diluc: "WolfsGravestone",
  Durin: "AthameArtis",
  Emilie: "LumidouceElegy",
  Escoffier: "SymphonistOfScents",
  Eula: "SongOfBrokenPines",
  Flins: "BloodsoakedRuins",
  Furina: "SplendorOfTranquilWaters",
  Ganyu: "AmosBow",
  HuTao: "StaffOfHoma",
  Ineffa: "FracturedHalo",
  KaedeharaKazuha: "FreedomSworn",
  KamisatoAyaka: "MistsplitterReforged",
  KamisatoAyato: "HaranGeppakuFutsu",
  Kinich: "FangOfTheMountainKing",
  Klee: "LostPrayerToTheSacredWinds",
  Lauma: "NightweaversLookingGlass",
  Linnea: "GoldenFrostboundOath",
  Lyney: "TheFirstGreatMagic",
  Mavuika: "AThousandBlazingSuns",
  Mualani: "SurfsUp",
  Nahida: "AThousandFloatingDreams",
  Navia: "Verdict",
  Nefer: "ReliquaryOfTruth",
  Neuvillette: "TomeOfTheEternalFlow",
  RaidenShogun: "EngulfingLightning",
  SangonomiyaKokomi: "EverlastingMoonglow",
  Shenhe: "CalamityQueller",
  Sigewinne: "SilvershowerHeartstrings",
  Skirk: "Azurelight",
  Tartaglia: "PolarStar",
  Tighnari: "HuntersPath",
  Varesa: "VividNotions",
  Varka: "GestOfTheMightyWolf",
  Venti: "ElegyForTheEnd",
  Wanderer: "TulaytullahsRemembrance",
  Wriothesley: "CashflowSupervision",
  Xianyun: "CranesEchoingCall",
  Xiao: "PrimordialJadeWingedSpear",
  Xilonen: "PeakPatrolSong",
  YaeMiko: "KagurasVerity",
  Yelan: "AquaSimulacra",
  Yoimiya: "ThunderingPulse",
  YumemizukiMizuki: "SunnyMorningSleepIn",
  Zhongli: "VortexVanquisher",
  Zibai: "LightbearingMoonshard",
};

/** Returns `C0R1` / `C0R0` for characters with a known 5★ signature weapon, or `C0` otherwise. */
export function consSigLabel(
  charKey: string,
  constellation: number,
  equippedWeaponKey?: string | null,
  refinement?: number | null,
): { text: string; hasSig: boolean; sigKey?: string } {
  const sig = SIGNATURE_WEAPONS[charKey];
  if (!sig) return { text: `C${constellation}`, hasSig: false };
  if (equippedWeaponKey && equippedWeaponKey === sig) {
    return { text: `C${constellation}R${refinement ?? 1}`, hasSig: true, sigKey: sig };
  }
  return { text: `C${constellation}R0`, hasSig: false, sigKey: sig };
}
