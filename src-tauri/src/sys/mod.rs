//! Thin wrappers around Windows APIs (windows-rs). Everything is read-only
//! except `recycle`, which only the cleaner calls after its safety checks.

pub mod apps;
pub mod clearing;
pub mod cpu;
pub mod disks;
pub mod drivers;
pub mod known_folders;
pub mod memory;
pub mod os;
pub mod perf;
pub mod pick;
pub mod processes;
pub mod recycle;
pub mod registry;
pub mod registry_clean;
pub mod repair;
pub mod services;
pub mod software_update;
pub mod startup;
pub mod startup_extras;
