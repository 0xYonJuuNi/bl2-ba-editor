# BL2 Profile Editor (Rust)

Offline, native Borderlands 2 profile CLI. No GUI, Java runtime, Gradle, or network
connection is required at runtime.

## Commands

```text
bl2 edit --file profile.bin
bl2 --file profile.bin
bl2 backup --file profile.bin
bl2 undo --file profile.bin
```

## Interactive editor

`bl2 edit --file profile.bin` (or `bl2 --file profile.bin`) opens the interactive
distribution editor. Available badass tokens are shown in a bright yellow,
high-contrast panel on the left, and the 14 categories are shown on the right as
larger bordered cards. The selected card has a dark-blue background; the list
scrolls when the terminal is too short to show every card.

- **Up/Down** selects a category (wrapping at either end).
- **Left** refunds one token from the selected category.
- **Right** spends one available token on the selected category.
- **s**, **F2**, or **Enter** saves the current distribution to the profile file.
- **b** creates a timestamped backup of the current on-disk profile.
- **u** restores the newest timestamped backup and reloads the session.
- **q**, **Esc**, or **Ctrl+C** quits. With unsaved changes, a warning asks for
  confirmation: **y** quits without saving, **s** saves and quits, and **n** or
  **Esc** returns to editing. If saving fails, the dialog stays open with the error.

Spending, refunding, and navigation only change the in-memory session; they do
not write the profile. Save writes the current distribution. Backup copies the
on-disk file without saving unsaved edits. Restore replaces the file with the
newest backup and reloads the session, so unsaved edits are discarded.

The `backup` and `undo` commands remain one-shot processes and use the same
backup implementation. File-based I/O is used for profile persistence.
Interactive mode requires a terminal.

## Project documents

- [Architecture](ARCHITECTURE.md)
- [Porting plan and feature checklist](PORTING.md)
- [Compatibility and verification contract](COMPATIBILITY.md)
- [Contributing and local checks](CONTRIBUTING.md)

## Build

Requires a Rust toolchain. Build and test offline with `cargo build --offline` and
`cargo test --offline` after dependencies are present in the local Cargo cache.
