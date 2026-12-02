//! Filesystem adapters for Nodlith.
//!
//! The storage crate owns path validation, scanning, atomic writes, note
//! creation, document reads, and index building. It returns `nodlith-core`
//! types and never depends on a UI.

pub mod archive;
pub mod filesystem;
pub mod ignore;
pub mod watcher;
