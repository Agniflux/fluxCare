pub mod apps;
pub mod clean;
pub mod manage;
pub mod scan;
pub mod startup;
pub mod system;

use serde::Serialize;

/// The product name is always written exactly like this.
pub const PRODUCT_NAME: &str = "fluxCare";
pub const TAGLINE: &str = "Your PC. In Good Health.";

/// Static, non-sensitive information about the running application.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct AppInfo {
    pub name: &'static str,
    pub tagline: &'static str,
    pub version: &'static str,
    pub os: &'static str,
    pub arch: &'static str,
    pub debug_build: bool,
}

impl AppInfo {
    pub fn current() -> Self {
        Self {
            name: PRODUCT_NAME,
            tagline: TAGLINE,
            version: env!("CARGO_PKG_VERSION"),
            os: std::env::consts::OS,
            arch: std::env::consts::ARCH,
            debug_build: cfg!(debug_assertions),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn product_name_spelling_is_fixed() {
        assert_eq!(PRODUCT_NAME, "fluxCare");
        assert_eq!(AppInfo::current().name, "fluxCare");
    }

    #[test]
    fn version_matches_cargo_package() {
        assert_eq!(AppInfo::current().version, env!("CARGO_PKG_VERSION"));
    }
}
