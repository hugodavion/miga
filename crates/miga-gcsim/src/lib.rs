//! Bridge to gcsim, the community combat simulator (https://github.com/genshinsim/gcsim).
//!
//! gcsim is AGPL and is never linked or copied: M.I.G.A. writes a configuration file
//! in gcsim's documented text format, runs the official gcsim program as a separate
//! process, and reads its JSON result.
//!
//! - [`config`]: the player's real characters, weapons and artifacts → gcsim config.
//! - [`result`]: the parts of gcsim's result M.I.G.A. shows.
//! - [`run`], [`net`]: gcsim releases, downloaded, checked and run.
//! - [`compat`]: whether a newer gcsim release still gives what M.I.G.A. reads.
//! - [`kqm`]: published rotations (KQM Sim Database).
//! - [`analysis`]: every rotation the player can field, ranked by the player's DPS.
//! - [`optimize`]: advice measured by gcsim (weapons, artifacts, progression).
//! - [`potential`]: Potential mode, which teams get optimised and which variants a player's weapons allow.

pub mod analysis;
pub mod compat;
pub mod config;
pub mod kqm;
pub mod net;
mod once;
pub mod optimize;
pub mod potential;
pub mod profile;
pub mod result;
pub mod run;
pub mod sample;

pub use config::*;
pub use result::*;
