# BL2 Badass Editor

BL2 Badass Editor is an offline, native Borderlands 2 profile editor. No GUI, Java
runtime, Gradle, or network connection is required at runtime. The interactive interface
is rendered with Ratatui.

## Run

```text
bl2-ba-editor
bl2-ba-editor <profile>
bl2-ba-editor --file <profile>
bl2-ba-editor -f <profile>
```

With no path, the editor uses a valid saved profile selection or searches the
standard Borderlands 2 `SaveData` locations for macOS, Windows (including
OneDrive), and Linux Steam/Proton (standard, Flatpak, and Snap). If multiple
profiles are found, it prompts for a selection. Explicit paths bypass detection.
The selected path is saved in the platform's `bl2-profile-editor/bl2.config`.
If no profile can be detected, the error lists the searched directories and
shows how to provide a custom profile file with `-f` or `--file`.

The application starts directly in the interactive editor. There are no one-shot
subcommands; backup and restore are available as controls inside the editor.

## Interactive editor

For example, `bl2-ba-editor --file profile.bin` opens the distribution editor. Available badass
tokens are shown in a cyan-accented rounded panel without a background fill on the left,
and the 14 categories are shown on the right as larger bordered cards. Cyan accents, muted
separators, and a pastel-blue selected-card background provide a cohesive visual hierarchy;
the list scrolls when the terminal is too short to show every card. The token balance uses
5-row, 6-column seven-segment digits centered in a four-digit field within the widened token panel when
space permits; narrow terminals use bold decimal digits. The panel includes **Right arrow: invest**
and **Left arrow: refund** hints. The available balance is capped at 9999 tokens.

- **Up/Down** selects a category (wrapping at either end).
- **Left** refunds one token from the selected category.
- **Right** spends one available token on the selected category.
- **r** refunds all tokens allocated to the selected category.
- **i** invests all available tokens into the selected category.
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
