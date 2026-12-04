import { describe, expect, it } from "vitest";
import gamedata from "../../../gamedata/gamedata.json";
import { SIGNATURE_WEAPONS, consSigLabel } from "../signatures";

describe("signatures", () => {
  const characters = new Set(Object.keys((gamedata as { characters: Record<string, unknown> }).characters));
  const weapons = new Set(Object.keys((gamedata as { weapons: Record<string, unknown> }).weapons));

  it("maps every signature entry to a real character and weapon in gamedata", () => {
    for (const [charKey, weaponKey] of Object.entries(SIGNATURE_WEAPONS)) {
      expect(characters.has(charKey), `unknown character key: ${charKey}`).toBe(true);
      expect(weapons.has(weaponKey), `unknown weapon key: ${weaponKey}`).toBe(true);
    }
  });

  it("formats C0R1, C0R0, and 4-star C6 labels accurately", () => {
    expect(consSigLabel("Skirk", 0, "Azurelight", 1)).toEqual({ text: "C0R1", hasSig: true, sigKey: "Azurelight" });
    expect(consSigLabel("Mavuika", 2, "WolfsGravestone", 1)).toEqual({ text: "C2R0", hasSig: false, sigKey: "AThousandBlazingSuns" });
    expect(consSigLabel("Bennett", 6, "AquilaFavonia", 1)).toEqual({ text: "C6", hasSig: false });
  });
});
