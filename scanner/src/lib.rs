//! Núcleo del escáner `cloak-scan`.
//!
//! Principios de diseño:
//! - **Fail-closed**: cualquier duda (denylist ausente/vacía, archivo ilegible,
//!   herramienta externa ausente) es un error con código de salida distinto de 0.
//! - **Enmascaramiento**: los términos sensibles nunca se escriben en claro en la
//!   salida, ni en texto humano ni en JSON.

pub mod cli;
pub mod denylist;
pub mod error;
pub mod exifmeta;
pub mod mask;
pub mod matcher;
pub mod model;
pub mod scan;
pub mod strip;
pub mod textscan;
pub mod video;
pub mod walk;

pub use error::ScanError;
