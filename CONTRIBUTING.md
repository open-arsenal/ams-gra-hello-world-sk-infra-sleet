# Contributing to Sleet

## Prerequisites

- [Podman](https://podman.io/getting-started/installation) (or Docker)
- [podman-compose](https://github.com/containers/podman-compose) (`pip install podman-compose`)
- Git
- GNU Make

For default native host execution (`CONTAINER=0`), install the following tools:

- Rust toolchain matching [`rust-toolchain.toml`](rust-toolchain.toml) (`rustfmt` and `clippy`)
- Python 3 (runs the Universal Command and Control Interface (UCI) schema generator self-test)
- `cargo-audit` and `cargo-deny` (used by `make audit`)
- `cargo-about` (used by `make licenses` to generate `THIRD_PARTY_LICENSES.html`)

The development container image (`sleet-dev:latest`, built with `make build-builder-image`) includes the pinned Rust toolchain, Python 3, and audit tools for containerized execution (`CONTAINER=1`) and continuous integration.

## Building and testing locally

Sleet uses the Unified Makefile Contract. By default (`CONTAINER ?= 0`), Make targets run directly on the host. If you set `CONTAINER=1`, Make wraps commands inside the `sleet-dev:latest` Podman container with the repository mounted at `/workspace`.

```bash
# Run the full verification gate (check, test, and audit) before opening a merge request
make gate

# Run the fast verification gate (check-fast and test-fast) during iteration
make gate-fast

# Fetch the pinned UCI v2.5 XML Schema Definition (XSD) files into spec/002.5.0/
make fetch-spec

# Compile the workspace in debug mode (cargo build --locked --workspace)
make build

# Check formatting and lints (cargo fmt --check and cargo clippy -D warnings)
make check-fast

# Check formatting, lints, and rustdoc generation
make check

# Run the UCI generator self-test and unit/binary tests
make test-fast

# Run the UCI generator self-test, workspace build, and full test suite
make test

# Format all workspace crates
make fmt

# Verify root governance files and run cargo-audit and cargo-deny checks
make audit

# Generate THIRD_PARTY_LICENSES.html with cargo-about
make licenses

# Build workspace rustdoc HTML into docs/html
make doc

# Remove build artifacts, generated docs, fetched schemas, license reports, and SBOM files
make clean
```

To run verification targets inside the development container without local Rust tooling:

```bash
# Build the builder and development container images (sleet-builder:latest and sleet-dev:latest)
make build-builder-image

# Run verification gates inside the development container
make gate-fast CONTAINER=1
make gate CONTAINER=1

# Build the production runtime container image (sleet:latest)
make build-runtime-image
make image
```

### Running the service and harness locally

Use the Compose targets to run Sleet and the local monitoring stack:

```bash
# Start the configured runtime image
make compose-up

# Build the runtime image locally and start the service
make compose-build-up

# Start or stop the development Compose overlay (compose.yaml and compose.dev.yaml)
make compose-dev-up
make compose-dev-down

# Start or stop the Prometheus and Grafana metrics stack (compose.metrics.yaml)
make compose-metrics-up
make compose-metrics-down
```

Use the harness targets to run the Open Mission Systems (OMS) Language-Agnostic Critical Abstraction Layer (LA-CAL) compliance harness against Sleet:

```bash
# Verify harness configuration, WebSocket connectivity, and OMS WebSocket Protocol (OWP) INIT handshake
make harness-preflight

# Run smoke-tier certification tests
make harness-smoke

# Run standard-tier certification tests
make harness-standard

# Run exhaustive-tier certification tests
make harness-exhaustive
```

## Code style and testing guidelines

### Code style and linting

- Format all Rust code with `rustfmt` (`make fmt`, configured for Rust 2024 edition in `rustfmt.toml`).
- Resolve all compiler and Clippy warnings (`cargo clippy --locked --workspace --all-targets -- -D warnings`, configured in `Cargo.toml` and `clippy.toml`).
- Document crate items so `cargo doc --locked --workspace --no-deps --document-private-items` succeeds without warnings (`missing_docs = "deny"` and `unsafe_code = "forbid"` are enforced in `Cargo.toml`).
- Keep `Cargo.lock` synchronized with `Cargo.toml`. All build, test, lint, and documentation commands pass `--locked`.

### Testing guidelines

- Test observable behavior and error paths rather than internal implementation details.
- Prefer inline fixtures, such as inline Tom's Obvious, Minimal Language (TOML) or XSD strings, over external files.
- Do not grep source code, logs, or command output as test assertions.
- Do not test file existence or repository directory structure in unit or integration tests.
- Cover one logical concept per test with a descriptive name.
- Use mocks or test doubles only for isolated unit tests. Exercise real interfaces in integration tests.

## Merge request guidelines

Before opening a Merge Request (MR), verify the following items:

1. **Full gate passes:** Run `make gate` and confirm all checks, tests, and audits succeed (`make gate-fast` during iteration).
2. **Code is formatted and warning-free:** Run `make fmt` and confirm Clippy (`-D warnings`) and rustdoc report zero warnings.
3. **Tests cover the change:** Add or update behavioral tests for new logic and failure paths. When modifying OWP handling, schema validation, or routing behavior, run the LA-CAL compliance harness (`make harness-smoke` or `make harness-exhaustive`).
4. **Documentation is updated:** Update `README.md` or files under `docs/` when changing configuration, interfaces, or runtime behavior.
5. **Commit messages are clear:** Describe what changed and why.

On merge requests and `main`, the CI pipeline builds the multi-architecture (`amd64` and `arm64`) builder images, runs `make gate` in the `validate` stage, builds the runtime images, runs the exhaustive LA-CAL compliance harness (`test-harness-amd64` and `test-harness-arm64`), runs container scanning, secret detection, and Static Application Security Testing (SAST), and generates CycloneDX Software Bill of Materials (SBOM) artifacts. All required jobs must pass before merge.

## Licensing

Sleet is licensed under the Apache License 2.0. See `LICENSE` and `INTENT.md`.

Third-party Rust crate dependencies are audited by `cargo deny` (`.cargo/deny.toml`) and `cargo audit`, and `cargo-about` generates `THIRD_PARTY_LICENSES.html` (`.cargo/about.toml` and `.cargo/about.hbs`).

When adding a non-crate dependency, record its license text in `LICENSES/<name>/LICENSE` and create `LICENSES/<name>/README.md` with YAML Ain't Markup Language (YAML) front matter specifying `LICENSE:` (Software Package Data Exchange (SPDX) identifier) and `SOURCE:` (upstream URL).
