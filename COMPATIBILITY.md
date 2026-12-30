# Compatibility and Verification Contract

## Supported scope

Only the currently known Borderlands 2 profile container, profile entry, stash, Gibbed-code, and item serial formats implemented by the Java reference are in scope.

This project does not promise support for other games or hypothetical future formats.

## Three mandatory compatibility dimensions

### 1. Semantic compatibility

Given the same supported input, Rust must expose and produce the same logical values and intended effects as the reference behavior.

Coverage includes:
- Golden Keys.
- Badass Rank and Tokens.
- All 14 Badass stats, including ordering and encoding/scaling.
- Customization states.
- Profile entry values.
- Four stash slots.
- Item type, balance, manufacturer, level/game-stage, and parts.
- Item create/edit/inspect results.

### 2. Binary compatibility

Rust must parse and produce structures accepted by the known BL2 format and relevant existing tools.

Coverage includes:
- Container headers and compression framing.
- Entry identifiers, types, lengths, and payloads.
- Unknown/unmodified entry preservation.
- Golden Key and stat encodings.
- Stash slot payloads.
- Gibbed code base64/framing and checksums.
- Item serial fields, part indices, and checksums.

Byte equality is required when the transformation is deterministic and should preserve bytes. For compression, different compressed streams may be valid: compare exact decompressed payloads and validate the generated container. For randomized item generation, compare decoded semantics and format validity unless a deterministic seed fixes the output.

### 3. Behavioral compatibility

Operations must have equivalent effects and safety properties:
- Edit supported profile values through the interactive editor.
- Apply profile changes atomically.
- Preserve container codecs used for profile loading and saving.
- Discover/select profiles.
- Create/list/restore backups.
- Read/write/clear/add stash entries.
- Inspect, edit, and create items.
- Search bundled assets.
- Reject invalid inputs without corrupting the profile.
- Produce predictable exit codes and diagnostics.

The CLI syntax and output presentation may be redesigned.

## Test independence

The Rust project must build, test, and run without Java, Gradle, a JVM, or network access.

Allowed:
- Static fixtures originally produced by Java.
- Expected values recorded from Java tests and independently checked.
- Known public format vectors.
- Hand-verified binary structures.

Not allowed:
- Invoking Java from Rust tests.
- A Java differential-test harness in CI.
- Requiring Java to regenerate test fixtures.
- Downloading fixtures or assets during tests.

Expected outputs must be checked into the repository. Do not generate the expected result using the same Rust function under test.

## Test matrix

| Area | Semantic assertion | Binary assertion | Behavioral assertion |
|---|---|---|---|
| Container | Decompressed payload is expected | Header/framing valid; payload exact | Invalid container fails safely |
| Entries | Parsed values match fixture | Known entries serialize correctly; unknown entries preserved | Read/write operations behave correctly |
| Profile data | All decoded fields match | Encodings match known vectors | Profile edits and validation work atomically |
| Stats | All 14 values and ordering match | Encoded bytes match known vectors | Bounds and invalid values handled correctly |
| Customizations | Unlock/lock states match | Entry payloads valid | All supported customization operations work |
| Container codecs | Compressed and binary payloads match | Valid container framing | Profile load/save roundtrips behave correctly |
| Backup | Restored content equals original | Exact original file bytes restored | Listing, create, restore, failure behavior |
| Profile discovery | Correct profile candidates | N/A | Platform paths and selection persistence |
| Stash | Four logical slots match | Slot payloads valid | Get/set/add/clear operations |
| Gibbed codec | Decoded item data matches | Framing/base64/checksum vectors | Invalid codes rejected or corrected per contract |
| Serial codec | Item fields/parts match | Serial bytes and checksums valid | Decode/encode round trips |
| Assets | Resolved definitions match | N/A | Search and DLC compatibility rules |
| Item edit/create | Resulting item semantics match | Encoded serial valid | Pasted-code and stash-slot workflows |

## Required fixture policy

Keep the current four shared profile fixtures:
- `profile1.bin`
- `profile1.bin.uncompressed`
- `profile1.json`
- `profile_data1.json`

The uploaded Java and Rust archives contain byte-identical copies of these four files. Preserve them as baseline fixtures.

Add separate fixture sets for:
- Valid and malformed entry records.
- Golden Key and stat encoding vectors.
- Customization payloads.
- Each stash slot state.
- Valid Gibbed codes, invalid checksums, and malformed codes.
- Known item serials covering each supported item category.
- Asset database schema and representative DLC entries.
- Backup/restore filesystem scenarios.

Each fixture should have a short provenance note and expected result. Java-origin fixtures may be retained as static data; Java must not be needed to run tests.

## Failure and corruption invariants

- Invalid input must not overwrite the original profile.
- A failed multi-value update must not partially apply.
- Unknown profile entries must not be silently discarded.
- Unsupported item formats must return explicit errors.
- Checksum correction must be visible to the caller.
- Temporary files must be cleaned up after failed writes.
- Backup restore must reproduce the exact backup bytes.
- Asset database parse/schema failures must be explicit.

## Release gate

Do not claim complete functional parity until:
- Every required feature in `PORTING.md` is implemented.
- Semantic, binary, and behavioral test coverage exists for every feature.
- All tests pass offline.
- Formatting and Clippy checks pass.
- A clean build does not require Java or network access.
- Windows, Linux, and macOS path behavior is tested or clearly scoped where the CI environment cannot execute a platform-specific test.
