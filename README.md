# BL2 Profile Editor (Rust)

Offline, native Borderlands 2 profile editor. No GUI, Java runtime, Gradle, or network
connection is required at runtime. The interactive interface is rendered with Ratatui.

## Run

```text
bl2 <profile>
bl2 --file <profile>
bl2 -f <profile>
```

The application starts directly in the interactive editor. There are no one-shot
subcommands; backup and restore are available as controls inside the editor.

## Interactive editor

For example, `bl2 --file profile.bin` opens the distribution editor. Available badass
tokens are shown in a cyan-accented rounded panel without a background fill on the left,
and the 14 categories are shown on the right as larger bordered cards. Cyan accents, muted
separators, and a pastel-blue selected-card background provide a cohesive visual hierarchy;
the list scrolls when the terminal is too short to show every card.

- **Up/Down** selects a category (wrapping at either end).
- **Left** refunds one token from the selected category.
- **Right** spends one available token on the selected category.
- **s**, **F2**, or **Enter** saves the current distribution to the profile file.
- **b** creates a timestamped backup of the current on-disk profile.
- **u** restores the newest timestamped backup and reloads the session.
- **q**, **Esc**, or **Ctrl+C** quits. With unsaved changes, the dialog asks
  **“Do you want to save your changes?”**: **y (Yes)** saves and quits, **n (No)**
  quits without saving, and **a** or **Esc (Abort)** returns to editing. If saving
  fails, the dialog stays open with the error.

Spending, refunding, and navigation only change the in-memory session; they do
not write the profile. Save writes the current distribution. Backup copies the
on-disk file without saving unsaved edits. Restore replaces the file with the
newest backup and reloads the session, so unsaved edits are discarded.

File-based I/O is used for profile persistence. Interactive mode requires a terminal.

## Project documents

- [Architecture](ARCHITECTURE.md)
- [Porting plan and feature checklist](PORTING.md)
- [Compatibility and verification contract](COMPATIBILITY.md)
- [Contributing and local checks](CONTRIBUTING.md)

## Build

Requires a Rust toolchain. Build and test offline with `cargo build --offline` and
`cargo test --offline` after dependencies are present in the local Cargo cache.
