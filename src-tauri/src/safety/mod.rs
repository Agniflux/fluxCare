//! Safety layer. Everything that may later delete or change files must pass
//! through these checks first. This module never modifies anything.

pub mod paths;
pub mod policy;

pub use policy::{Policy, Protection, SafetyError};
