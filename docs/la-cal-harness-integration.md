# LA-CAL Harness Integration

The Sleet test suite runs against the containerized [`la-cal-harness`](https://gitlab.com/open-arsenal/ams-gra/hello-world-sk/test/la-cal-harness) to validate OWP (OMS WebSocket Protocol) behavior.

## Harness Configuration

The harness strictly asserts against a provided configuration file containing the expected topics and services.
Developers must maintain `config/harness.yaml` to mirror Sleet's active `config/harness-server.toml` and `harness-services.d/` directory.
If you add a new topic or service to Sleet's certification harness, you **must** also update `config/harness.yaml` or the certification tests will fail with `-ERR Illegal-State`.

`config/harness-services.d/` contains the test-only service definition loaded by `config/harness-server.toml`:

- `config/harness-services.d/harness-tester-service.toml`: registers `service_id = "harness-tester"` (`service_uuid = "00000000-0000-4000-8000-000000000001"`) across the eleven mission topics exercised by `pytest /harness/tests/cert/` (`config/harness.yaml`).

This file in `config/harness-services.d/` is not copied into the production runtime container image (`Containerfile` copies only `config/services.d/*`).

## Running the Harness Locally

Sleet's `Makefile` wraps the harness integration using the `compose.harness.yaml` overlay.

```bash
# Validates harness config and network connection to Sleet
make harness-preflight

# Fast validation (integrated into `make gate`)
make harness-smoke

# Standard validation
make harness-standard

# Extensive validation
make harness-exhaustive
```

If you modify Sleet's message schemas or add topics, remember to align `config/harness.yaml` with your `config/harness-server.toml` and `config/harness-services.d/*.toml` definitions.
