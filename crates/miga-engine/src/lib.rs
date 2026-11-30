//! M.I.G.A.'s own calculations, kept after the move to gcsim (docs/PLAN.md):
//!
//! - `stats`: final character stats (shown in the app, checked against gcsim);
//! - `reactions`: reaction formulas shown in the encyclopedia (reference data).
//!
//! Combat numbers (damage, DPS, rotations) come from gcsim, never from here.

pub mod reactions;
pub mod stats;
