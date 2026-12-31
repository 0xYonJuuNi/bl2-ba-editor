# BL2 Badass Editor

BL2 Badass Editor is an offline, native Borderlands 2 profile editor written in Rust.

It allowed redistribution of earned badass tokens between bonus categories. It, by design, does not support putting arbitrary numbers in any of the categories.

![BL2 Badass Editor screenshot](screenshot.png)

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
5-row, 5-column seven-segment digits centered in a six-digit field within the widened token panel when
space permits; narrow terminals use bold decimal digits. The panel includes **[Right] invest 1**,
**[i] invest all**, **[Left] refund 1**, and **[r] refund all** hints. The available balance is capped at 999999 tokens.

- **Up/Down** selects a category (wrapping at either end).
- **Left** refunds one token from the selected category.
- **Right** spends one available token on the selected category.
- **r** refunds all tokens allocated to the selected category.
- **i** invests all available tokens into the selected category.
- **s** saves the current distribution to the profile file and automatically
  creates a timestamped backup of the current on-disk profile first.
- **B** creates a timestamped backup of the current on-disk profile.
- **R** lists all timestamped backups in an overlay with bracketed UTC `YYYY-MM-DD HH:MM` date prefixes.
  Use **Up/Down** to select one, **Enter** to restore it, **d** to delete the selected backup,
  and **Esc** or **q** to cancel.
- **u** restores the newest timestamped backup directly and reloads the session.
- **q**, **Esc**, or **Ctrl+C** quits. With unsaved changes, the dialog asks
  **“Do you want to save your changes?”**: **y (Yes)** saves and quits, **n (No)**
  quits without saving, and **a** or **Esc (Abort)** returns to editing. If saving
  fails, the dialog stays open with the error.

Spending, refunding, and navigation only change the in-memory session; they do
not write the profile. Save writes the current distribution. Every save or
restore of an existing profile first creates a backup of its on-disk bytes.
**B** creates an additional backup without saving unsaved edits. Restore replaces
the file with the selected backup (or the newest backup with **u**) and reloads
the session, so unsaved edits are discarded.

File-based I/O is used for profile persistence. Interactive mode requires a terminal.

## Build

Requires a Rust toolchain. Build and test offline with `cargo build --offline` and
`cargo test --offline` after dependencies are present in the local Cargo cache.
