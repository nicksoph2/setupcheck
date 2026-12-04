//! setupcheck: a setup checker for open-source Rust apps.

/// The version as a person sees it. The machine form is the package version
/// (`0.0.1-alpha`), used in the JSON results.
pub const DISPLAY_VERSION: &str = "0.01 alpha";

pub mod appbuild;
pub mod appfile;
pub mod checks;
pub mod cli;
pub mod closing;
pub mod fix;
pub mod install;
pub mod locate;
pub mod output;
pub mod platform;
pub mod prompt;
pub mod report;
pub mod script;
pub mod settings;
pub mod system;
pub mod validate;
pub mod version;

#[cfg(test)]
pub(crate) mod fake;
