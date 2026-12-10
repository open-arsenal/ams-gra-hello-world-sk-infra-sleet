# All build args — defined once at the top.
# CI overrides BUILDER_PREFIX/BUILDER_TAG to pull cached builder from registry.
ARG BUILD_IMAGE=quay.io/almalinuxorg/almalinux:10.2-20261114
ARG RUNTIME_IMAGE=quay.io/almalinuxorg/10-micro:10.2-20261114
ARG DEV_BASE_IMAGE=dev
ARG BASE_BUILDER_IMAGE=
ARG BUILDER_PREFIX=
ARG BUILDER_TAG=
ARG RUSTUP_VERSION=1.29.1
ARG RUSTUP_SHA256_X86_64=dda7234360b7f578ca8b0ddcb80145646fa61a67c1720a5abc7051b35c9fcb71
ARG RUSTUP_SHA256_AARCH64=15f6e4ce9f583b929c996c91562bad6d4454f3281de858b02cdfdef615fac433
ARG CARGO_AUDIT_VERSION=0.23.0
ARG CARGO_AUDIT_SHA256_X86_64=b77993532b253fcbf550996d7716465ec3d734d4e74e7f87bfb65a19add0fb59
ARG CARGO_AUDIT_SHA256_AARCH64=00eff3158429b9629abe8748e971f29f99ee53d4cff54a25072cbb15167bdda8
ARG CARGO_DENY_VERSION=0.20.2
ARG CARGO_DENY_SHA256_X86_64=9f12ed4c49936e09b48bf862b595cde2fe64fcbd9d74dfacac6131ca824c8d5f
ARG CARGO_DENY_SHA256_AARCH64=995c82be0defc7a025cae49a2aa2644ce8245c9a3318fc4103907c6a285e8c7d
ARG CARGO_ABOUT_VERSION=0.9.3
ARG CARGO_ABOUT_SHA256_X86_64=3ad1e94ea1e63d69d1961f4fb15ccbbe9575d906111f96d2cb4dce6df48f71b4
ARG CARGO_ABOUT_SHA256_AARCH64=eb4d9ff6ebd2518152a8308729431a04b3836e71d2bd5ead7aea69f91a71162e
ARG CARGO_CHEF_VERSION=0.1.78
ARG CARGO_CHEF_SHA256_X86_64=aca691abfbfbbe00d482e0ed2249eec3091b65e96a0ce92947fb5b254d48b16d
ARG CARGO_CHEF_SHA256_AARCH64=cd59b90fce5fa84c4189648fec33404ec5491791eebdb812df5e7fca8336408d

# ---- Dev ----
FROM ${BUILD_IMAGE} AS dev
ARG RUSTUP_VERSION
ARG RUSTUP_SHA256_X86_64
ARG RUSTUP_SHA256_AARCH64
ARG CARGO_AUDIT_VERSION
ARG CARGO_AUDIT_SHA256_X86_64
ARG CARGO_AUDIT_SHA256_AARCH64
ARG CARGO_DENY_VERSION
ARG CARGO_DENY_SHA256_X86_64
ARG CARGO_DENY_SHA256_AARCH64
ARG CARGO_ABOUT_VERSION
ARG CARGO_ABOUT_SHA256_X86_64
ARG CARGO_ABOUT_SHA256_AARCH64
ARG CARGO_CHEF_VERSION
ARG CARGO_CHEF_SHA256_X86_64
ARG CARGO_CHEF_SHA256_AARCH64

RUN dnf install -y gcc gcc-c++ git make ca-certificates curl python3 pkgconf-pkg-config tar gzip xz \
    && dnf clean all

ENV RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH="/usr/local/cargo/bin:${PATH}" \
    CARGO_INCREMENTAL=0 \
    CARGO_TARGET_DIR=/build/target \
    CARGO_PROFILE_DEV_DEBUG=0 \
    CARGO_PROFILE_TEST_DEBUG=0

COPY rust-toolchain.toml /tmp/rust-toolchain.toml
RUN ARCH_UNAME="$(uname -m)" \
    && if [ "${ARCH_UNAME}" = "x86_64" ]; then \
         RUSTUP_SHA256="${RUSTUP_SHA256_X86_64}"; \
         CARGO_AUDIT_SHA256="${CARGO_AUDIT_SHA256_X86_64}"; \
         CARGO_DENY_SHA256="${CARGO_DENY_SHA256_X86_64}"; \
         CARGO_ABOUT_SHA256="${CARGO_ABOUT_SHA256_X86_64}"; \
         CARGO_CHEF_SHA256="${CARGO_CHEF_SHA256_X86_64}"; \
       else \
         RUSTUP_SHA256="${RUSTUP_SHA256_AARCH64}"; \
         CARGO_AUDIT_SHA256="${CARGO_AUDIT_SHA256_AARCH64}"; \
         CARGO_DENY_SHA256="${CARGO_DENY_SHA256_AARCH64}"; \
         CARGO_ABOUT_SHA256="${CARGO_ABOUT_SHA256_AARCH64}"; \
         CARGO_CHEF_SHA256="${CARGO_CHEF_SHA256_AARCH64}"; \
       fi \
    && RUST_VERSION=$(grep 'channel' /tmp/rust-toolchain.toml | awk -F'"' '{print $2}') \
    && curl -fsSL -o /tmp/rustup-init "https://static.rust-lang.org/rustup/archive/${RUSTUP_VERSION}/${ARCH_UNAME}-unknown-linux-gnu/rustup-init" \
    && echo "${RUSTUP_SHA256}  /tmp/rustup-init" | sha256sum -c - \
    && chmod +x /tmp/rustup-init \
    && /tmp/rustup-init -y --no-modify-path --profile minimal --default-toolchain "${RUST_VERSION}" -c rustfmt -c clippy \
    && rm -f /tmp/rustup-init /tmp/rust-toolchain.toml \
    && mkdir -p /usr/local/cargo/bin \
    && curl -fsSL -o /tmp/cargo-audit.tgz "https://github.com/rustsec/rustsec/releases/download/cargo-audit%2Fv${CARGO_AUDIT_VERSION}/cargo-audit-${ARCH_UNAME}-unknown-linux-gnu-v${CARGO_AUDIT_VERSION}.tgz" \
    && echo "${CARGO_AUDIT_SHA256}  /tmp/cargo-audit.tgz" | sha256sum -c - \
    && tar -xzf /tmp/cargo-audit.tgz -C /usr/local/cargo/bin --strip-components=1 "cargo-audit-${ARCH_UNAME}-unknown-linux-gnu-v${CARGO_AUDIT_VERSION}/cargo-audit" \
    && curl -fsSL -o /tmp/cargo-deny.tar.gz "https://github.com/EmbarkStudios/cargo-deny/releases/download/${CARGO_DENY_VERSION}/cargo-deny-${CARGO_DENY_VERSION}-${ARCH_UNAME}-unknown-linux-musl.tar.gz" \
    && echo "${CARGO_DENY_SHA256}  /tmp/cargo-deny.tar.gz" | sha256sum -c - \
    && tar -xzf /tmp/cargo-deny.tar.gz -C /usr/local/cargo/bin --strip-components=1 "cargo-deny-${CARGO_DENY_VERSION}-${ARCH_UNAME}-unknown-linux-musl/cargo-deny" \
    && curl -fsSL -o /tmp/cargo-about.tar.gz "https://github.com/EmbarkStudios/cargo-about/releases/download/${CARGO_ABOUT_VERSION}/cargo-about-${CARGO_ABOUT_VERSION}-${ARCH_UNAME}-unknown-linux-musl.tar.gz" \
    && echo "${CARGO_ABOUT_SHA256}  /tmp/cargo-about.tar.gz" | sha256sum -c - \
    && tar -xzf /tmp/cargo-about.tar.gz -C /usr/local/cargo/bin --strip-components=1 "cargo-about-${CARGO_ABOUT_VERSION}-${ARCH_UNAME}-unknown-linux-musl/cargo-about" \
    && curl -fsSL -o /tmp/cargo-chef.tar.xz "https://github.com/LukeMathWalker/cargo-chef/releases/download/v${CARGO_CHEF_VERSION}/cargo-chef-${ARCH_UNAME}-unknown-linux-musl.tar.xz" \
    && echo "${CARGO_CHEF_SHA256}  /tmp/cargo-chef.tar.xz" | sha256sum -c - \
    && tar -xJf /tmp/cargo-chef.tar.xz -C /usr/local/cargo/bin --strip-components=1 "cargo-chef-${ARCH_UNAME}-unknown-linux-musl/cargo-chef" \
    && chmod 0755 /usr/local/cargo/bin/cargo-audit /usr/local/cargo/bin/cargo-deny /usr/local/cargo/bin/cargo-about /usr/local/cargo/bin/cargo-chef \
    && rm -f /tmp/cargo-audit.tgz /tmp/cargo-deny.tar.gz /tmp/cargo-about.tar.gz /tmp/cargo-chef.tar.xz \
    && rm -rf /build/target \
    && mkdir -p /build/target \
    && chmod -R a+rwX /build /usr/local/cargo /usr/local/rustup

# ---- Planner ----
FROM ${DEV_BASE_IMAGE} AS planner
WORKDIR /build
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

# ---- Dependencies (UCI spec + Cargo external dependencies) ----
FROM ${DEV_BASE_IMAGE} AS deps
ARG CI_SERVER_FQDN=gitlab.com
ARG OPEN_ARSENAL_NAMESPACE=open-arsenal
ARG UCI_REPO=https://${CI_SERVER_FQDN}/${OPEN_ARSENAL_NAMESPACE}/uci/standard.git
ARG UCI_REF=73a286fc4b881d9f328dbd64148525606a92c33a
ARG UCI_SCHEMA_VERSION=002.5.0
ARG UCI_SCHEMA_FILENAME=UCI_MessageDefinitions_v2_5_0.xsd
ARG UCI_SECURITY_MARKINGS_FILENAME=UCI_SecurityMarkings_v2_5_0.xsd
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

COPY --from=planner /build/recipe.json recipe.json

RUN cargo chef cook --locked --release --workspace --recipe-path recipe.json \
    && cargo chef cook --locked --tests --workspace --recipe-path recipe.json \
    && find /build -mindepth 1 -maxdepth 1 ! -name target ! -name spec -exec rm -rf {} + \
    && chmod -R a+rwX /build/target /usr/local/cargo

# ---- Builder Base (Resolves to pre-compiled base or compiled deps) ----
FROM ${BASE_BUILDER_IMAGE:-deps} AS builder-base

# ---- Builder ----
FROM builder-base AS builder
ARG UCI_SCHEMA_VERSION=002.5.0
ARG UCI_SCHEMA_FILENAME=UCI_MessageDefinitions_v2_5_0.xsd
ENV CARGO_INCREMENTAL=0 \
    SLEET_SCHEMA_PATH=/build/spec/${UCI_SCHEMA_VERSION}/${UCI_SCHEMA_FILENAME}
WORKDIR /build

COPY . .
RUN sed -i \
      -e "s#^schema_path = .*#schema_path = \"/opt/sleet/spec/${UCI_SCHEMA_VERSION}/${UCI_SCHEMA_FILENAME}\"#" \
      -e "s#^schema_version = .*#schema_version = \"${UCI_SCHEMA_VERSION}\"#" \
      config/container/server.toml \
    && python3 scripts/generate_uci_types.py --self-test \
    && cargo build --locked --workspace --release \
    && chmod -R a+rwX /usr/local/cargo \
    && cargo doc --locked --workspace --no-deps --document-private-items \
    && cargo about generate --config .cargo/about.toml .cargo/about.hbs > THIRD_PARTY_LICENSES.html

# ---- Builder Cache ----
# Local builds: resolves to the `builder` stage above (BUILDER_PREFIX and BUILDER_TAG are empty).
# CI builds: resolves to the registry image pushed by the build-builder job.
FROM ${BUILDER_PREFIX}builder${BUILDER_TAG} AS builder-cache

# ---- Runtime ----
FROM ${RUNTIME_IMAGE} AS runtime
ARG CI_SERVER_FQDN=gitlab.com
ARG OPEN_ARSENAL_NAMESPACE=open-arsenal
ARG UCI_REPO=https://${CI_SERVER_FQDN}/${OPEN_ARSENAL_NAMESPACE}/uci/standard.git
ARG UCI_REF=73a286fc4b881d9f328dbd64148525606a92c33a
ARG UCI_SCHEMA_VERSION=002.5.0
ARG UCI_SCHEMA_FILENAME=UCI_MessageDefinitions_v2_5_0.xsd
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

ENV SLEET_BIND_ADDRESS=0.0.0.0 \
    SLEET_METRICS_ADDRESS=0.0.0.0 \
    SLEET_METRICS_PORT=21312

HEALTHCHECK --interval=5s --timeout=3s --start-period=10s --retries=3 \
  CMD ["/usr/local/bin/sleet", "--health-check"]

ENTRYPOINT ["sleet"]
