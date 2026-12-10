# Changelog

All notable changes to Hello World Starter Kit (HWSK) `infra/sleet` will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Calendar Versioning](https://calver.org/) (`vYYYY.MM.NN`).

## [v2026.11.01](https://gitlab.com/open-arsenal/ams-gra/hello-world-sk/infra/sleet/-/releases/v2026.11.01) ([diff](https://gitlab.com/open-arsenal/ams-gra/hello-world-sk/infra/sleet/-/compare/v2026.10.02...v2026.11.01))

### Added

- Directional publish and subscribe topic access controls (`allowed_pub_topics` and `allowed_sub_topics`) with least-privilege allowlists across bundled service profiles.
- Open Mission Systems (OMS) WebSocket Protocol (OWP) service profile for `service-controller` and `ServiceStatus` publish authorization for `graupel` and `supercell`.
- Public `sleet` Rust library crate exposing schema parsing, facet compilation, and validation APIs.
- Container healthcheck (`sleet --health-check`) and `restart: unless-stopped` policy in `compose.yaml`.
- Project icon asset (`docs/sleet-icon.png`).

### Changed

- Upgraded container base images to AlmaLinux 10.2.
- Upgraded Rust to `1.98.1` and Cargo workspace dependencies.
- Upgraded metrics and harness images to Prometheus `v3.15.0`, Grafana `13.2.2`, and `test/la-cal-harness` `v2026.11.01`.
- Defaulted local bind addresses to `127.0.0.1` and added `SLEET_BIND_ADDRESS` and `SLEET_METRICS_ADDRESS` environment overrides (`0.0.0.0` in `Containerfile`).

### Fixed

- Added periodic Prometheus metric upkeep so histogram distributions drain continuously between scrapes.
- Ran `--health-check` synchronously without starting the async runtime.

## [v2026.10.02](https://gitlab.com/open-arsenal/ams-gra/hello-world-sk/infra/sleet/-/releases/v2026.10.02) ([diff](https://gitlab.com/open-arsenal/ams-gra/hello-world-sk/infra/sleet/-/compare/v2026.10.01...v2026.10.02))

### Changed

- Standardized `CONTRIBUTING.md` to HWSK conventions.
- Adopted centralized CI builder caching.
- Updated the compliance harness image tag to `v2026.10.02`.

### Fixed

- Corrected the `docs/compliance` link in `README.md`.

### Security

- Verified `rustup-init` downloads with SHA-256 checksums in `Containerfile`.
- Restricted anonymous Grafana access in `compose.metrics.yaml` to `Viewer`.

## [v2026.10.01](https://gitlab.com/open-arsenal/ams-gra/hello-world-sk/infra/sleet/-/releases/v2026.10.01) ([diff](https://gitlab.com/open-arsenal/ams-gra/hello-world-sk/infra/sleet/-/compare/v2026.09.01...v2026.10.01))

### Added

- Unified HWSK `Makefile` workflow and shared CI pipeline configuration.
- Support for unqualified and Clark-notation OWP message names in `sleet_types` and `CalClient`.
- Lexical validation for built-in XML Schema Definition (XSD) date, time, hex, and base64 types in the OMS JSON schema validator.

### Changed

- Parameterized upstream schema and container registry namespaces across build and bundling workflows.
- Enforced locked Cargo workspace builds and bundled third-party license reports in release archives.
- Upgraded metrics and harness images to Prometheus `v3.13.4`, Grafana `13.0.11`, and `test/la-cal-harness` `v2026.10.01`.
- Renamed the OMS compliance specification document to `docs/compliance/oms-platform-description-document.md`.

### Fixed

- Enforced `Sec-WebSocket-Protocol: owp` subprotocol verification during `CalClient` handshakes.
- Rejected prohibited schema elements declared with `maxOccurs="0"` in the OMS JSON validator.
- Preserved 64-bit integer precision and rejected non-finite floats during XSD range facet evaluation.
- Resolved XML namespace prefixes across included XSD schemas and halted startup on facet compilation errors.
- Bounded the `sleet --health-check` HTTP response reader to prevent unbounded memory growth.

## [v2026.09.01](https://gitlab.com/open-arsenal/ams-gra/hello-world-sk/infra/sleet/-/releases/v2026.09.01) ([diff](https://gitlab.com/open-arsenal/ams-gra/hello-world-sk/infra/sleet/-/compare/v2026.06.01...v2026.09.01))

### Added

- Multi-architecture (`linux/amd64` and `linux/arm64`) container builds, CycloneDX Software Bill of Materials (SBOM) generation, and compliance harness validation.
- Standalone native `sleet` binaries and per-architecture runtime and developer kit release archives.

### Security

- Upgraded Rust dependencies to resolve security advisories.

## [v2026.06.01](https://gitlab.com/open-arsenal/ams-gra/hello-world-sk/infra/sleet/-/releases/v2026.06.01)

### Added

- Initial release.

---

## Releases

- **[v2026.11.01](https://gitlab.com/open-arsenal/ams-gra/hello-world-sk/infra/sleet/-/releases/v2026.11.01)** ([diff](https://gitlab.com/open-arsenal/ams-gra/hello-world-sk/infra/sleet/-/compare/v2026.10.02...v2026.11.01))
- **[v2026.10.02](https://gitlab.com/open-arsenal/ams-gra/hello-world-sk/infra/sleet/-/releases/v2026.10.02)** ([diff](https://gitlab.com/open-arsenal/ams-gra/hello-world-sk/infra/sleet/-/compare/v2026.10.01...v2026.10.02))
- **[v2026.10.01](https://gitlab.com/open-arsenal/ams-gra/hello-world-sk/infra/sleet/-/releases/v2026.10.01)** ([diff](https://gitlab.com/open-arsenal/ams-gra/hello-world-sk/infra/sleet/-/compare/v2026.09.01...v2026.10.01))
- **[v2026.09.01](https://gitlab.com/open-arsenal/ams-gra/hello-world-sk/infra/sleet/-/releases/v2026.09.01)** ([diff](https://gitlab.com/open-arsenal/ams-gra/hello-world-sk/infra/sleet/-/compare/v2026.06.01...v2026.09.01))
- **[v2026.06.01](https://gitlab.com/open-arsenal/ams-gra/hello-world-sk/infra/sleet/-/releases/v2026.06.01)**

[v2026.11.01]: https://gitlab.com/open-arsenal/ams-gra/hello-world-sk/infra/sleet/-/compare/v2026.10.02...v2026.11.01
[v2026.10.02]: https://gitlab.com/open-arsenal/ams-gra/hello-world-sk/infra/sleet/-/compare/v2026.10.01...v2026.10.02
[v2026.10.01]: https://gitlab.com/open-arsenal/ams-gra/hello-world-sk/infra/sleet/-/compare/v2026.09.01...v2026.10.01
[v2026.09.01]: https://gitlab.com/open-arsenal/ams-gra/hello-world-sk/infra/sleet/-/compare/v2026.06.01...v2026.09.01
[v2026.06.01]: https://gitlab.com/open-arsenal/ams-gra/hello-world-sk/infra/sleet/-/releases/v2026.06.01
