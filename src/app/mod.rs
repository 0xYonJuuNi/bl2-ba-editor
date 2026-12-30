//! Application services that orchestrate profile operations.
//!
//! The binary only selects a profile path. Backup/restore is shared by the
//! interactive session. The interactive module isolates Ratatui terminal I/O
//! from its terminal-independent editable session state.

pub mod backup;
pub mod interactive;
pub mod profile;
