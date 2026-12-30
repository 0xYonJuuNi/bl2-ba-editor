//! Application services that orchestrate profile operations.
//!
//! CLI parsing lives in the binary. Backup/restore is shared by the one-shot
//! commands and interactive session. The interactive module isolates terminal
//! I/O from its terminal-independent editable session state.

pub mod backup;
pub mod interactive;
pub mod profile;
