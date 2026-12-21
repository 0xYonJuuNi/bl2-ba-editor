# BL2 Profile Editor (Rust)

Offline, native Borderlands 2 profile CLI. No GUI, Java runtime, Gradle, or network
connection is required at runtime.

## Commands

```text
bl2 get --file profile.bin [VALUE ...]
bl2 set --file profile.bin TYPE VALUE [TYPE VALUE ...]
bl2 set --file profile.bin all max
bl2 backup --file profile.bin
bl2 undo --file profile.bin
bl2 convert INPUT --output OUTPUT [--input-format auto|compressed-lzo|binary]
              [--output-format auto|compressed-lzo|binary]
```

`convert` handles the compressed LZO profile container and its uncompressed binary
entry stream. `auto` detects compressed input by validating/decompressing its
container; output defaults to compressed for `.bin`/`.profile` and binary otherwise.
Conversion parses the entry stream before writing and preserves untouched original
entry records.

All commands are one-shot processes. File-based I/O is used; conversion does not
stream from stdin or to stdout.

## Project documents

- [Architecture](ARCHITECTURE.md)
- [Porting plan and feature checklist](PORTING.md)
- [Compatibility and verification contract](COMPATIBILITY.md)
- [Contributing and local checks](CONTRIBUTING.md)

## Build

Requires a Rust toolchain. Build and test offline with `cargo build --offline` and
`cargo test --offline` after dependencies are present in the local Cargo cache.
