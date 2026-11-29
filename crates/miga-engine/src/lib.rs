//! M.I.G.A. calculation engine (see docs/ENGINE_DESIGN.md).
//!
//! Layer 1 (`stats`): final stats. Layer 2 (`reactions`): reaction formulas.

pub mod combat;
pub mod compile;
pub mod damage;
pub mod gauge;
pub mod reactions;
pub mod rotation;
pub mod state;
pub mod stats;
pub mod team;
pub mod timeline;
