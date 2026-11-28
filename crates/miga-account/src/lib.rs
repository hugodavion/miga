//! Account data for M.I.G.A.: raw GOOD model, normalized model, import.

pub mod extras;
pub mod good;
pub mod import;
pub mod model;

pub use import::{ImportError, ImportReport, ImportWarning, import_good_str};
pub use model::Account;
