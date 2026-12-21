# Contributing

## Development prerequisites

- A supported stable Rust toolchain with Cargo.
- No Java, Gradle, or JVM is required.
- No network connection is required to run the test suite after dependencies are available locally.

## Local checks

Run from the repository root:

```sh
cargo fmt --all -- --check
cargo test --all-targets --all-features
cargo clippy --all-targets --all-features -- -D warnings
```

For an offline verification after dependencies have been cached:

```sh
cargo test --offline --all-targets --all-features
cargo build --offline --release
```

The offline commands verify Cargo does not need to fetch dependencies at that point. They do not prove that a machine with an empty Cargo cache can build without previously obtaining crate sources.

## Change discipline

- Make focused, reviewable changes.
- Preserve the existing profile engine unless a defect or missing requirement justifies a change.
- Add regression tests before or alongside bug fixes.
- Do not use Java as a runtime or test oracle.
- Do not add network access, remote assets, telemetry, or update checks.
- Do not silently drop unknown profile entries.
- Validate a complete mutation before writing.
- Keep CLI presentation out of domain and binary modules.
- Update `PORTING.md` status only when the stated acceptance tests exist and pass.

## Compatibility evidence

For every ported feature, record:
- Reference behavior/source location.
- Fixture and expected result provenance.
- Semantic tests.
- Binary tests.
- Behavioral tests.
- Known limitations.

See `PORTING.md` and `COMPATIBILITY.md`.
