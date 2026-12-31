# Java-to-Rust Porting Plan
## Startup and I/O contract

The interactive-only application accepts an optional profile path as a positional argument or through `-f`/`--file`. When omitted, it uses a valid saved selection or discovers profiles in the platform-specific Borderlands 2 `SaveData` directories. It starts directly in the Ratatui editor; one-shot CLI commands are not part of the current interface. Do not add stdin input or stdout output modes; profile I/O remains path-based.


## Scope and binding decisions

This project is a native, offline Borderlands 2 profile and stash editor implemented in Rust.

- The existing Rust repository is the implementation baseline. Extend it incrementally; do not rewrite it.
- The Java repository is a behavioral and format reference only.
- The Rust project must build, test, and run without Java, Gradle, a Java runtime, or a Java test harness.
- Java-generated fixtures and independently verified expected values may remain as static test data.
- The product is a CLI application. GUI, desktop-app packaging, generic terminal REPL behavior, and Java-specific infrastructure are out of scope. The interactive badass-distribution editor is supported.
- Functional parity is required. The CLI command hierarchy, argument names, output formatting, and error presentation may be redesigned.
- Runtime operation is fully offline. All required asset definitions are bundled.
- Scope is limited to currently known Borderlands 2 profile and item formats. Do not build generic multi-game or hypothetical future-format frameworks.
- Unknown profile entries must be preserved when possible. Unsupported item formats must fail explicitly rather than be reinterpreted.

## Completion standard

Every feature is complete only when all three dimensions are verified:

1. **Semantic compatibility:** the same logical profile/item values and effects.
2. **Binary compatibility:** valid game/tool-compatible structures, with byte-for-byte equality where deterministic and meaningful.
3. **Behavioral compatibility:** equivalent user-visible operations, validation, side effects, and failure behavior.

Do not require compressed-container byte identity when different valid compressors produce different streams. Instead, require successful decompression and exact equality of the uncompressed payload. For deterministic encodings, require exact bytes. For intentionally variable encodings, require validity and semantic equivalence.

## Status definitions

- `[x] Existing`: code exists in the uploaded Rust baseline. This is not a claim that it has been independently re-audited or that all parity tests pass.
- `[ ] TODO`: required functionality not yet present in the Rust baseline.
- `[ ] Verify`: implementation exists but the stated parity contract still needs explicit tests.

## Existing Rust baseline

- [x] Profile container compression/decompression (`src/profile/container.rs`)
- [x] Profile entry model (`src/profile/entry.rs`)
- [x] Binary entry reader (`src/profile/reader.rs`)
- [x] Binary entry writer (`src/profile/writer.rs`)
- [x] Profile data model and conversion (`src/profile/data.rs`, `converter.rs`)
- [x] Golden Key encoding (`src/profile/golden_keys.rs`)
- [x] Badass stat model/encoding (`src/profile/stats.rs`)
- [x] Customization handling (`src/profile/customizations.rs`)
- [x] Preservation-related tests (`tests/entry_preservation.rs`)
- [x] Profile/container/stat/customization/Golden Key tests
- [x] Extract profile loading, value access, validation, and persistence into `src/app/profile.rs`
- [x] Implement backup and restore in the interactive editor.
- [x] Render the interactive editor with Ratatui.
- [x] Implement profile discovery, selection, and persisted configuration
- [ ] Implement stash slots and conversion
- [ ] Implement Gibbed code codec and checksum behavior
- [ ] Implement item serial decoder and encoder
- [ ] Implement bundled asset database loader, validation, and search
- [ ] Implement item resolution, inspection, editing, and creation
- [ ] Complete CLI integration tests and cross-platform behavior tests

## Feature inventory and Java reference map

### Profile container and entries

Java reference classes:
- `EntriesContainerFormat`
- `ProfileEntries`
- `ProfileEntry`
- `ProfileEntryDataHandler`
- `ProfileEntryDataType`
- `ProfileEntryIterator`
- `ProfileEntryReader`
- `ProfileEntryWriter`
- `BinaryProfileEntryReader`
- `BinaryProfileEntryWriter`
- `JsonProfileEntryReader`
- `JsonProfileEntryWriter`
- `TableProfileEntryWriter`

Rust baseline:
- `src/profile/container.rs`
- `src/profile/entry.rs`
- `src/profile/reader.rs`
- `src/profile/writer.rs`

Checklist:
- [ ] Verify all known entry data types and numeric type identifiers.
- [ ] Verify lengths, offsets, headers, and malformed-entry handling.
- [ ] Preserve unknown entries and unrelated data during edits.
- [ ] Verify raw binary and JSON import/export.
- [ ] Implement table output if it is part of the exposed conversion contract.
- [ ] Add independent fixtures for malformed and boundary cases.

### Profile domain data

Java reference classes:
- `ProfileData`
- `ProfileDataConverter`
- `ProfileDataHandler`
- `ProfileDataValueType`
- `ProfileStatType`
- `ProfileStats`
- `ProfileStatsEncoding`
- `ProfileCustomizations`
- `GoldenKeysEncoding`
- `CombinedContainerFormat`
- `ProfileDataContainerFormat`
- `JsonProfileDataReader`
- `JsonProfileDataWriter`
- `TableProfileDataWriter`

Rust baseline:
- `src/profile/data.rs`
- `src/profile/converter.rs`
- `src/profile/stats.rs`
- `src/profile/customizations.rs`
- `src/profile/golden_keys.rs`

Checklist:
- [ ] Verify Golden Keys decode/encode and boundary behavior.
- [ ] Verify Badass Rank and Badass Tokens limits and encoding.
- [ ] Verify all 14 Badass stats, order, scaling, and encoding.
- [ ] Verify unlock/lock behavior for all supported customizations.
- [ ] Verify all six Java conversion formats: `COMPRESSED_LZO`, `BINARY`, `JSON`, `TABLE`, `JSON_DATA`, `TABLE_DATA`.
- [ ] Verify import validation and preservation of fields not represented by decoded data.
- [ ] Verify multi-value assignment and all-values maximum behavior at the application layer.

### CLI and profile lifecycle

Java reference classes:
- `Main`
- `MainProfileCommand`
- `GetCommand`
- `SetCommand`
- `ConvertCommand`
- `BackupCommand`
- `UndoCommand`
- `ChangeProfileCommand`
- `ProfileAutoDetector`
- `ProfileConfig`
- `ProfileDataCache`
- `ValueFormatter`

Rust baseline:
- `src/main.rs` selects the profile path; profile loading/saving live in `src/app/profile.rs`, shared backup/restore in `src/app/backup.rs`, and the Ratatui interactive editor in `src/app/interactive.rs`.

Checklist:
- [x] Separate profile-path startup, profile application services, and domain/file-format code.
- [x] Provide interactive profile editing and token distribution.
- [ ] Implement additional conversion formats for library use (no convert CLI command).
- [x] Implement timestamped backup creation.
- [x] Implement backup listing.
- [x] Implement selected-backup deletion and date-labelled restore entries.
- [x] Implement latest-backup restore with exact-byte restoration.
- [x] Provide interactive backup and restore controls.
- [x] Implement Windows, macOS, and Linux profile discovery supported by the Java behavior.
- [x] Cover Windows Documents/OneDrive paths and Linux Steam/Proton standard, Flatpak, and Snap paths where applicable.
- [x] Implement profile selection and persisted selection during discovery.
- [ ] Implement the `change-profile` command for switching profiles after startup.
- [x] Keep explicit `--file` profile-path startup available.
- [ ] Separate stdout data from stderr diagnostics.
- [ ] Define stable exit-code behavior and non-interactive operation.
- [ ] Make profile writes transactional and preserve file permissions where supported.

### Stash and item serialization

Java reference classes:
- `AssetLibrary`
- `DecodedSerial`
- `GibbedCodec`
- `ItemResolver`
- `ResolvedItem`
- `SerialDecoder`
- `SerialEncoder`
- `StashConverter`
- `StashSlot`

Rust baseline:
- `src/stash/mod.rs` is currently empty.

Checklist:
- [ ] Implement all four stash slots and their profile-entry mapping.
- [ ] Implement stash read/write conversion.
- [ ] Implement Gibbed code parsing and formatting.
- [ ] Implement checksum validation, correction, and warning behavior.
- [ ] Implement serial decoding for known BL2 item formats.
- [ ] Implement deterministic serial encoding where the format supports it.
- [ ] Implement item type, balance, manufacturer, and part resolution.
- [ ] Implement item inspection from a stash slot or pasted code.
- [ ] Implement item editing, including level/game-stage and part replacement/removal.
- [ ] Implement item creation for all categories supported by the Java application.
- [ ] Validate DLC/content compatibility restrictions as the Java application does.
- [ ] Reject malformed and unsupported serials safely.
- [ ] Test known Gibbed codes and independently checked serial/checksum vectors.

### Asset database

Java resource:
- `src/main/resources/at/swimmesberger/bo2/profile/stash/asset-library-manager.json`

Rust destination:
- `assets/stash/asset-library-manager.json`

Checklist:
- [ ] Keep the complete source asset database bundled in the Rust repository.
- [ ] Load it locally; no HTTP, remote lookup, or runtime download.
- [ ] Validate the database schema and required collections at startup or first use.
- [ ] Implement the Java-supported libraries: weapon types, item types, weapon parts, item parts, manufacturers, and balances.
- [ ] Implement case-insensitive multi-term search with underscore-as-word-separator behavior.
- [ ] Preserve base-game and DLC definitions.
- [ ] Validate item part/content compatibility.
- [ ] Add database integrity tests and representative search fixtures.
- [ ] Document asset provenance and license/redistribution constraints before publishing binaries.

### Platform, configuration, and backups

Checklist:
- [ ] Implement platform-specific profile roots and candidate discovery.
- [ ] Support multiple detected profiles.
- [ ] Persist selected profile using a documented local configuration format.
- [ ] Keep config and backup paths separate from game data where appropriate.
- [ ] Test missing directories, permissions, stale config, and interrupted writes.
- [ ] Ensure backup restore reproduces exact original bytes.

## Suggested delivery sequence

1. Baseline audit and documentation (this plan).
2. Refactor the existing Rust CLI into thin command handlers and application services without changing current profile behavior.
3. Complete profile conversion and domain parity.
4. Add transactional backup/restore.
5. Add platform detection and configuration.
6. Implement stash container/slot mapping and Gibbed codec.
7. Implement serial decoding/encoding.
8. Bundle and implement asset database resolution/search.
9. Implement item inspection, editing, and creation.
10. Complete cross-platform integration tests, docs, and offline release builds.

## Current implementation boundary

The current Rust CLI is deliberately not represented as full Java feature parity.
The following substantial Java capabilities remain unported: JSON/TABLE entry
conversion, JSON_DATA/TABLE_DATA conversion, the `change-profile` command, stash
slot mapping, Gibbed codes, serial decoding/encoding, asset lookup, and item
inspect/edit/create commands. Do not treat the project as
feature-complete until these are implemented and verified against the Java
reference and independent fixtures.

## Release gate

A release must not claim complete parity until every required checklist item is complete and the test suite covers semantic, binary, and behavioral compatibility. The Rust build and test pipeline must not invoke Java or access the network.
