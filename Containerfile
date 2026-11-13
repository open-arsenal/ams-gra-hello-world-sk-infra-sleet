# All build args — defined once at the top.
# CI overrides BUILDER_PREFIX/BUILDER_TAG to pull cached builder from registry.
ARG BUILD_IMAGE=quay.io/almalinuxorg/almalinux:10.1-20260129
ARG RUNTIME_IMAGE=quay.io/almalinuxorg/10-micro:10.1-20260129
ARG BASE_BUILDER_IMAGE=
ARG BUILDER_PREFIX=
ARG BUILDER_TAG=
ARG CI_SERVER_FQDN=gitlab.com
ARG OPEN_ARSENAL_NAMESPACE=open-arsenal
ARG UCI_REPO=https://${CI_SERVER_FQDN}/${OPEN_ARSENAL_NAMESPACE}/uci/standard.git
ARG UCI_REF=73a286fc4b881d9f328dbd64148525606a92c33a
ARG UCI_SCHEMA_VERSION=002.5.0
ARG UCI_SCHEMA_FILENAME=UCI_MessageDefinitions_v2_5_0.xsd
ARG UCI_SECURITY_MARKINGS_FILENAME=UCI_SecurityMarkings_v2_5_0.xsd

# ---- Dev ----
FROM ${BUILD_IMAGE} AS dev

RUN dnf install -y gcc git make ca-certificates curl python3 pkgconf-pkg-config \
    && dnf clean all

COPY rust-toolchain.toml /tmp/rust-toolchain.toml
RUN RUST_VERSION=$(grep 'channel' /tmp/rust-toolchain.toml | awk -F'"' '{print $2}') \
    && case "$(uname -m)" in \
         x86_64) RUST_ARCH="x86_64-unknown-linux-gnu"; RUSTUP_SHA256="dda7234360b7f578ca8b0ddcb80145646fa61a67c1720a5abc7051b35c9fcb71" ;; \
         aarch64) RUST_ARCH="aarch64-unknown-linux-gnu"; RUSTUP_SHA256="15f6e4ce9f583b929c996c91562bad6d4454f3281de858b02cdfdef615fac433" ;; \
         *) echo "Unsupported architecture: $(uname -m)" >&2; exit 1 ;; \
       esac \
    && curl --proto '=https' --tlsv1.2 -sSf -o /tmp/rustup-init "https://static.rust-lang.org/rustup/archive/1.29.1/${RUST_ARCH}/rustup-init" \
    && echo "${RUSTUP_SHA256}  /tmp/rustup-init" | sha256sum -c - \
    && chmod +x /tmp/rustup-init \
    && /tmp/rustup-init -y --default-toolchain "${RUST_VERSION}" \
    && rm -f /tmp/rustup-init \
    && rm -f /tmp/rust-toolchain.toml

ENV PATH="/root/.cargo/bin:${PATH}"

RUN rustup component add rustfmt clippy \
    && cargo install cargo-audit --version 0.22.1 --locked \
    && cargo install cargo-deny --version 0.19.4 --locked \
    && cargo install cargo-about --version 0.9.0 --locked --features cli

ENV RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH="/usr/local/cargo/bin:${PATH}"

RUN mv /root/.rustup /usr/local/rustup \
    && mv /root/.cargo /usr/local/cargo \
    && chmod -R a+rwX /usr/local/rustup /usr/local/cargo

# ---- Dependencies (UCI spec + Cargo external dependencies) ----
FROM dev AS deps
ARG UCI_REPO
ARG UCI_REF
ARG UCI_SCHEMA_VERSION
ARG UCI_SCHEMA_FILENAME
ARG UCI_SECURITY_MARKINGS_FILENAME
WORKDIR /build

RUN rm -rf /tmp/uci \
    && mkdir -p /tmp/uci \
    && git -C /tmp/uci init --initial-branch=main \
    && git -C /tmp/uci remote add origin "$UCI_REPO" \
    && git -C /tmp/uci fetch --depth 1 origin "$UCI_REF" \
    && git -C /tmp/uci checkout --detach FETCH_HEAD \
    && mkdir -p "spec/${UCI_SCHEMA_VERSION}" \
    && cp "/tmp/uci/03_OAC-STD-002_RevE_UCI_Schema_v2_5/${UCI_SCHEMA_FILENAME}" "spec/${UCI_SCHEMA_VERSION}/" \
    && cp "/tmp/uci/03_OAC-STD-002_RevE_UCI_Schema_v2_5/${UCI_SECURITY_MARKINGS_FILENAME}" "spec/${UCI_SCHEMA_VERSION}/" \
    && rm -rf /tmp/uci

COPY README.md Cargo.toml Cargo.lock clippy.toml rustfmt.toml ./
COPY .cargo/ .cargo/
COPY sleet/Cargo.toml sleet/Cargo.toml
COPY sleet-types/Cargo.toml sleet-types/Cargo.toml
COPY sleet-client/Cargo.toml sleet-client/Cargo.toml

RUN mkdir -p sleet/src sleet-types/src sleet-client/src \
    && echo '//! Stub' > sleet-types/src/lib.rs \
    && echo '//! Stub' > sleet-client/src/lib.rs \
    && printf '//! Stub\nfn main() {}\n' > sleet/src/main.rs \
    && cargo build --locked --workspace --release \
    && rm -rf sleet/ sleet-types/ sleet-client/ target/release/deps/sleet* target/release/deps/libsleet* target/release/sleet

# ---- Builder Base (Resolves to pre-compiled base or compiled deps) ----
FROM ${BASE_BUILDER_IMAGE:-deps} AS builder-base

# ---- Builder ----
FROM builder-base AS builder
ARG UCI_REPO
ARG UCI_REF
ARG UCI_SCHEMA_VERSION
ARG UCI_SCHEMA_FILENAME
ARG UCI_SECURITY_MARKINGS_FILENAME
WORKDIR /build

RUN if [ ! -d "spec/${UCI_SCHEMA_VERSION}" ]; then \
      rm -rf /tmp/uci \
      && mkdir -p /tmp/uci \
      && git -C /tmp/uci init --initial-branch=main \
      && git -C /tmp/uci remote add origin "$UCI_REPO" \
      && git -C /tmp/uci fetch --depth 1 origin "$UCI_REF" \
      && git -C /tmp/uci checkout --detach FETCH_HEAD \
      && mkdir -p "spec/${UCI_SCHEMA_VERSION}" \
      && cp "/tmp/uci/03_OAC-STD-002_RevE_UCI_Schema_v2_5/${UCI_SCHEMA_FILENAME}" "spec/${UCI_SCHEMA_VERSION}/" \
      && cp "/tmp/uci/03_OAC-STD-002_RevE_UCI_Schema_v2_5/${UCI_SECURITY_MARKINGS_FILENAME}" "spec/${UCI_SCHEMA_VERSION}/" \
      && rm -rf /tmp/uci; \
    fi

COPY README.md Cargo.toml Cargo.lock clippy.toml rustfmt.toml ./
COPY .cargo/ .cargo/
COPY scripts/ scripts/
COPY sleet/ sleet/
COPY sleet-client/ sleet-client/
COPY sleet-types/ sleet-types/
COPY config/ config/
RUN sed -i \
    -e "s#^schema_path = .*#schema_path = \"/opt/sleet/spec/${UCI_SCHEMA_VERSION}/${UCI_SCHEMA_FILENAME}\"#" \
    -e "s#^schema_version = .*#schema_version = \"${UCI_SCHEMA_VERSION}\"#" \
    config/container/server.toml

ENV SLEET_SCHEMA_PATH=/build/spec/${UCI_SCHEMA_VERSION}/${UCI_SCHEMA_FILENAME}
RUN python3 scripts/generate_uci_types.py --self-test
RUN cargo build --locked --workspace --release \
    && cargo doc --locked --workspace --no-deps --document-private-items \
    && cargo about generate --config .cargo/about.toml .cargo/about.hbs > THIRD_PARTY_LICENSES.html

# ---- Builder Cache ----
# Local builds: resolves to the `builder` stage above (BUILDER_PREFIX and BUILDER_TAG are empty).
# CI builds: resolves to the registry image pushed by the build-builder job.
FROM ${BUILDER_PREFIX}builder${BUILDER_TAG} AS builder-cache

# ---- Runtime ----
FROM ${RUNTIME_IMAGE} AS runtime
ARG UCI_REPO
ARG UCI_REF
ARG UCI_SCHEMA_VERSION
ARG UCI_SCHEMA_FILENAME
LABEL org.sleet.uci.schema_version="${UCI_SCHEMA_VERSION}" \
      org.sleet.uci.schema_filename="${UCI_SCHEMA_FILENAME}" \
      org.sleet.uci.repo="${UCI_REPO}" \
      org.sleet.uci.ref="${UCI_REF}"
RUN echo 'app:x:1000:1000::/home/app:/bin/sh' >> /etc/passwd && \
    echo 'app:x:1000:' >> /etc/group && \
    mkdir -p /home/app /opt/sleet && chown 1000:1000 /home/app /opt/sleet

COPY --from=builder-cache /build/target/release/sleet /usr/local/bin/sleet
COPY --from=builder-cache /build/spec/ /opt/sleet/spec/
COPY --from=builder-cache --chown=1000:1000 /build/config/container/server.toml /opt/sleet/config/server.toml
COPY --from=builder-cache --chown=1000:1000 /build/config/services.d/* /opt/sleet/config/services.d/

USER 1000
WORKDIR /opt/sleet

ENV SLEET_METRICS_PORT=21312

HEALTHCHECK --interval=10s --timeout=3s --retries=3 \
  CMD sleet --health-check || exit 1

ENTRYPOINT ["sleet"]
