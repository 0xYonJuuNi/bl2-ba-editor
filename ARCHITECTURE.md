# Architecture
## Startup and I/O

The binary accepts an optional profile path as a positional argument or through
`-f`/`--file`. When omitted, it uses a valid saved selection or discovers profiles
in the platform-specific Borderlands 2 `SaveData` directories. It starts directly
in the interactive editor; one-shot subcommands are not part of the current
interface. Ratatui renders the terminal UI through its Crossterm backend, while
profile input and output remain path-based. Standard-input and standard-output
streaming modes remain out of scope.


## Product boundary

BL2 Badass Editor is a native Rust terminal application for the currently known Borderlands 2 profile and item formats. It is not a generic game-save framework.

The existing Rust profile engine is the foundation. Refactor incrementally and preserve tested behavior.

## Layering

```text
Startup (profile path and exit codes)
                 |
                 v
Application services (use-case orchestration)
       |         |          |          |
       v         v          v          v
   Profile     Stash      Item       Backup
   service    service    service     service
       \         |          |          /
        \        |          |         /
         v       v          v        v
        BL2 domain model and binary codecs
                         |
             Local filesystem + bundled assets
```

### Startup layer

Responsibilities:
- Read the optional positional or `-f`/`--file` profile path.
- Resolve a saved or automatically detected path when no explicit path is given.
- Invoke the interactive application.
- Report usage, discovery, and terminal errors.

Must not:
- Parse profile binary structures.
- Implement one-shot backup, undo, or conversion commands.
- Own backup transaction logic.

### Application layer

Implemented modules: `src/app/`, with profile use cases in `src/app/profile.rs`,
platform discovery and persisted selection in `src/app/discovery.rs`, timestamped
backup and exact-byte restore in `src/app/backup.rs`, and the Ratatui interactive
editor in `src/app/interactive.rs`.

Responsibilities:
- Coordinate profile load, mutation, validation, and save.
- Coordinate stash and item use cases.
- Apply backup-before-write policy where requested.
- Resolve explicit versus configured profile paths.
- Return structured results rather than printing.
- Coordinate interactive session state, explicit save operations, and backup/restore.
- Ask “Do you want to save your changes?” with save, discard, and abort actions
  before quitting a dirty interactive session.
- Keep interactive Backup limited to the current on-disk file; Restore reloads the
  restored profile and discards unsaved in-memory edits.

Keep profile use cases independent of argument parsing and terminal rendering.
The interactive session state is isolated from Ratatui rendering in
`src/app/interactive.rs`.

### Profile domain and binary layer

Retain the existing `src/profile/` modules:
- `container`
- `entry`
- `reader`
- `writer`
- `data`
- `converter`
- `stats`
- `customizations`
- `golden_keys`

Responsibilities:
- Known BL2 container compression/decompression.
- Entry parsing and serialization.
- Domain decoding/encoding.
- Unknown-entry preservation.
- Conversion between supported representations.

The binary layer must not depend on CLI or platform discovery.

### Stash and item layer

Grow `src/stash/` around concrete BL2 concepts:
- `slot` / stash conversion
- `gibbed` codec
- `serial` decode/encode
- `item` model and editing
- `assets` database and search
- `resolver` for types, balances, manufacturers, parts, and content compatibility

Avoid generic plugin registries and abstractions for other games or speculative formats.

### Platform and configuration

`src/app/discovery.rs` contains platform-specific save-root discovery, profile
scanning, selection, and the persisted `profile.path` setting. Keep this
platform-specific path discovery out of the profile parser and binary codecs.

## Current/target repository layout

```text
src/
  main.rs
  lib.rs
  error.rs
  cli/
    mod.rs
    args.rs
    output.rs
    commands/
  app/
    mod.rs
    profile.rs
    discovery.rs
    backup.rs
    interactive.rs
    stash.rs
    item.rs
  profile/
    (retain current modules)
  stash/
    mod.rs
    slot.rs
    gibbed.rs
    serial.rs
    item.rs
    assets.rs
    resolver.rs
  backup/
    mod.rs
    manager.rs
  platform/
    mod.rs
    detection.rs
  config/
    mod.rs
    settings.rs
assets/
  stash/
    asset-library-manager.json
tests/
  fixtures/
  profile/
  stash/
  backup/
  platform/
  cli/
```

This is a target direction, not a requirement to create empty modules immediately. Introduce modules when implementing their first real use case.

## Persistence and safety

Profile writes should be transactional:
1. Read and retain original bytes.
2. Parse and validate the requested mutation.
3. Serialize to a temporary sibling file.
4. Re-read/decompress and validate the generated output.
5. Flush/sync where supported.
6. Replace the destination.
7. Remove temporary artifacts on failure.

Do not overwrite the source when parsing, validation, or serialization fails. Preserve permissions where supported. Backup/restore must be independently tested.

## Offline asset data

The complete asset database is bundled at `assets/stash/asset-library-manager.json`. It is static application data, not a plugin or network service.

The initial implementation may embed it with `include_str!` and parse it locally. Validate its schema and report malformed bundled data clearly. Do not add runtime downloads, telemetry, update checks, or remote lookups.

## Dependencies

Keep the existing dependencies unless a concrete feature requires a change. Evaluate every new crate for:
- Need and maintenance status.
- Offline runtime behavior.
- Platform support.
- License compatibility.
- Whether the standard library or an existing dependency suffices.

No Java, Gradle, JVM, or Java test process may be required.
