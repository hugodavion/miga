// The "full energy at the start" filter: gcsim starts every character with full
// energy unless the rotation's author wrote `start_energy` for it (10 of 6,025 KQM
// rotations do, measured on gcsim v2.50.0). Such rotations are hidden by default.
import type { Ranked } from "./api";

export const FULL_ENERGY_KEY = "teams-full-energy";

/** True when the author wrote no start_energy: every character starts with full energy. */
export const startsFull = (r: Ranked): boolean => Object.keys(r.assumptions?.startEnergy ?? {}).length === 0;

/** The player's choice, kept for the session; on unless they unchecked the box. */
export const fullEnergyOnly = (): boolean => sessionStorage.getItem(FULL_ENERGY_KEY) !== "0";

/** `rs` without the rotations that do not start full, when the choice is on. */
export const keepStart = (rs: Ranked[]): Ranked[] => (fullEnergyOnly() ? rs.filter(startsFull) : rs);
