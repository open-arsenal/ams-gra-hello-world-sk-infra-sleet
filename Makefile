# ==============================================================================
# Sleet Makefile (Unified Interface with Container Switch)
# ==============================================================================

SHELL := /usr/bin/env bash

# Execution Mode: 0 = native direct execution (default), 1 = wrap in Podman dev container
CONTAINER  ?= 0
IMAGE_NAME ?= sleet
TAG        ?= latest

ifeq ($(CONTAINER),1)
EXEC := podman run --rm \
	$(if $(shell [ -t 0 ] && echo 1),-it,) \
	--userns=keep-id \
	-v $(CURDIR):/workspace:Z \
	-e CARGO_INCREMENTAL=0 \
	-e CARGO_TARGET_DIR=/workspace/target/container \
	-w /workspace \
	$(IMAGE_NAME)-dev:$(TAG)
else
EXEC :=
endif

# Command Definitions
CMD_BUILD          := cargo build --locked --workspace
DEFAULT_UCI_SCHEMA := spec/002.5.0/UCI_MessageDefinitions_v2_5_0.xsd
CMD_UCI_SELF_TEST  := python3 scripts/generate_uci_types.py --schema "$${SLEET_SCHEMA_PATH:-$(DEFAULT_UCI_SCHEMA)}" --self-test
CMD_TEST           := $(CMD_UCI_SELF_TEST) && cargo test --locked --workspace
CMD_TEST_FAST      := $(CMD_UCI_SELF_TEST) && cargo test --locked --workspace --lib --bins
CMD_CHECK_FAST     := cargo fmt --all -- --check && cargo clippy --locked --workspace --all-targets -- -D warnings
PREBUILT_DOC       := $(shell if [ "$(CONTAINER)" != "1" ] && { [ -n "$${CI:-}" ] || [ "$(CURDIR)" = "/build" ]; } && [ "$${CARGO_TARGET_DIR:-}" = "/build/target" ] && [ -d /build/target/doc ]; then echo 1; fi)
PREBUILT_LICENSES  := $(shell if [ "$(CONTAINER)" != "1" ] && { [ -n "$${CI:-}" ] || [ "$(CURDIR)" = "/build" ]; } && [ -f /build/THIRD_PARTY_LICENSES.html ]; then echo 1; fi)
CMD_DOC            := $(if $(PREBUILT_DOC),true,cargo doc --locked --workspace --no-deps --document-private-items)
CMD_CHECK          := $(CMD_CHECK_FAST) && $(CMD_DOC)
CMD_FMT            := cargo fmt --all
CMD_AUDIT          := cargo audit
CMD_DENY           := cargo deny --config .cargo/deny.toml check
CMD_LICENSES       := $(if $(PREBUILT_LICENSES),[ -f THIRD_PARTY_LICENSES.html ] || cp /build/THIRD_PARTY_LICENSES.html ./,cargo about generate --config .cargo/about.toml .cargo/about.hbs > THIRD_PARTY_LICENSES.html)

# ---- Schema Fetching ----
SPEC_VERSION ?= 002.5.0
CI_SERVER_FQDN ?= gitlab.com
OPEN_ARSENAL_NAMESPACE ?= open-arsenal
UCI_REPO ?= https://$(CI_SERVER_FQDN)/$(OPEN_ARSENAL_NAMESPACE)/uci/standard.git
UCI_REF := 73a286fc4b881d9f328dbd64148525606a92c33a
UCI_SCHEMA_DIR := 03_OAC-STD-002_RevE_UCI_Schema_v2_5

.PHONY: fetch-spec ensure-spec
fetch-spec:
	rm -rf /tmp/uci-clone
	mkdir -p /tmp/uci-clone
	git -C /tmp/uci-clone init --initial-branch=main
	git -C /tmp/uci-clone remote add origin $(UCI_REPO)
	git -C /tmp/uci-clone fetch --depth 1 origin $(UCI_REF)
	git -C /tmp/uci-clone checkout --detach FETCH_HEAD
	mkdir -p spec/$(SPEC_VERSION)
	cp /tmp/uci-clone/$(UCI_SCHEMA_DIR)/UCI_MessageDefinitions_v2_5_0.xsd spec/$(SPEC_VERSION)/
	cp /tmp/uci-clone/$(UCI_SCHEMA_DIR)/UCI_SecurityMarkings_v2_5_0.xsd spec/$(SPEC_VERSION)/
	rm -rf /tmp/uci-clone
	@echo "Schema files written to spec/$(SPEC_VERSION)/ from $(UCI_REF)"

ensure-spec:
	@if [ ! -f "$${SLEET_SCHEMA_PATH:-spec/002.5.0/UCI_MessageDefinitions_v2_5_0.xsd}" ]; then \
		if [ -f /build/spec/002.5.0/UCI_MessageDefinitions_v2_5_0.xsd ]; then \
			mkdir -p spec/002.5.0 && cp -r /build/spec/002.5.0/* spec/002.5.0/; \
		else \
			$(MAKE) fetch-spec; \
		fi; \
	fi

.PHONY: build test test-fast check check-fast fmt audit licenses gate gate-fast clean \
	build-builder-image build-runtime-image image doc

# ── CANONICAL DEVELOPMENT TARGETS (Native or Container-Switched) ─────────────
build:
	$(EXEC) $(CMD_BUILD)

test: ensure-spec
	$(EXEC) sh -c '$(CMD_TEST)'

test-fast: ensure-spec
	$(EXEC) sh -c '$(CMD_TEST_FAST)'

check:
	$(EXEC) sh -c '$(CMD_CHECK)'

check-fast:
	$(EXEC) sh -c '$(CMD_CHECK_FAST)'

fmt:
	$(EXEC) $(CMD_FMT)

audit:
	@test -f LICENSE || test -f LICENSE.md || { echo "ERROR: LICENSE or LICENSE.md must exist at repository root"; exit 1; }
	@test -f INTENT.md || { echo "ERROR: INTENT.md must exist at repository root"; exit 1; }
	@test -f CONTRIBUTING.md || { echo "ERROR: CONTRIBUTING.md must exist at repository root"; exit 1; }
	@if [ "$(CONTAINER)" = "1" ]; then \
		$(EXEC) sh -c '$(CMD_AUDIT) && $(CMD_DENY)'; \
	elif command -v cargo-audit >/dev/null 2>&1 && command -v cargo-deny >/dev/null 2>&1; then \
		$(CMD_AUDIT) && $(CMD_DENY); \
	else \
		echo "cargo-audit or cargo-deny not installed on host; skipping native audit (enforced in container/CI)"; \
	fi

licenses:
	@if [ "$(CONTAINER)" = "1" ]; then \
		$(EXEC) sh -c '$(CMD_LICENSES)'; \
	elif command -v cargo-about >/dev/null 2>&1; then \
		$(CMD_LICENSES); \
	else \
		echo "cargo-about not installed on host; run with CONTAINER=1 to generate licenses"; \
	fi

doc:
	$(EXEC) sh -c '$(CMD_DOC) && mkdir -p docs && rm -rf docs/html && cp -r "$${CARGO_TARGET_DIR:-target}/doc" docs/html'

gate-fast: check-fast test-fast
	@echo "gate-fast passed."

gate: check test audit
	@echo "gate passed."

clean:
	rm -rf target dist build .cache tmp docs/html spec/
	rm -f THIRD_PARTY_LICENSES.html sbom-*.cdx.json

# ── CONTAINER IMAGE ASSEMBLY ──────────────────────────────────────────────────
build-builder-image:
	podman build --target builder -t $(IMAGE_NAME)-builder:$(TAG) -t $(IMAGE_NAME)-dev:$(TAG) -f Containerfile .

build-runtime-image:
	podman build --target runtime -t $(IMAGE_NAME):$(TAG) -f Containerfile .

image: build-runtime-image

# ── COMPOSE & HARNESS INTEGRATION ─────────────────────────────────────────────
COMPOSE ?= podman-compose
HARNESS_COMPOSE = $(COMPOSE) -f compose.yaml -f compose.dev.yaml -f compose.harness.yaml

.PHONY: compose-up compose-build-up compose-dev-up compose-metrics-up compose-metrics-down compose-dev-down \
	harness-preflight harness-smoke harness-standard harness-exhaustive

compose-up:
	$(COMPOSE) up

compose-build-up:
	$(COMPOSE) -f compose.yaml -f compose.build.yaml up --build

compose-dev-up:
	$(COMPOSE) -f compose.yaml -f compose.dev.yaml up --build

compose-metrics-up:
	$(COMPOSE) -f compose.metrics.yaml up

compose-metrics-down:
	$(COMPOSE) -f compose.metrics.yaml down

compose-dev-down:
	$(COMPOSE) -f compose.yaml -f compose.dev.yaml down

harness-preflight:
	$(HARNESS_COMPOSE) run --rm harness python -m la_cal_harness.preflight --config /harness/config/harness.yaml --url ws://sleet:9000

harness-smoke:
	$(HARNESS_COMPOSE) run --rm harness pytest tests/cert/ -v --validation-tier smoke

harness-standard:
	$(HARNESS_COMPOSE) run --rm harness pytest tests/cert/ -v --validation-tier standard

harness-exhaustive:
	$(HARNESS_COMPOSE) run --rm harness pytest tests/cert/ -v --validation-tier exhaustive
