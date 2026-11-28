//! Nodlith domain models and rules.
//!
//! This crate has no UI, filesystem, or Tauri dependency. Storage adapters
//! perform I/O and return these types to the desktop layer.

pub mod dto;
pub mod graph;
pub mod index;
pub mod markdown;
pub mod paths;
pub mod search;
pub mod vault;
