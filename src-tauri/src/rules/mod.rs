//! The rules engine: rule format, variables, name matching, the built-in
//! catalog and the dry-run scanner. Nothing in here deletes anything.

pub mod catalog;
pub mod glob;
pub mod model;
pub mod scan;
pub mod vars;
