//! Thin, read-only wrappers around Windows APIs (windows-rs). Nothing here
//! changes the system. Each module returns plain data from `models`.

pub mod cpu;
pub mod disks;
pub mod known_folders;
pub mod memory;
pub mod os;
pub mod registry;
