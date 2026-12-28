# Compiles the bot inside Docker; the runtime image holds only the release binary.
# The build stage runs natively on the build host and cross-compiles for linux/amd64 or linux/arm64.
# Bookworm, to link against the same glibc as the cc-debian12 runtime.
FROM --platform=$BUILDPLATFORM rust:1.96-bookworm AS build
ARG BUILDARCH
ARG TARGETARCH
RUN case "$BUILDARCH" in \
        amd64|arm64) ;; \
        *) echo "Unsupported build platform linux/$BUILDARCH: build on linux/amd64 or linux/arm64" >&2; exit 1 ;; \
    esac \
    && case "$TARGETARCH" in \
        amd64) echo x86_64-unknown-linux-gnu > /rust-target ;; \
        arm64) echo aarch64-unknown-linux-gnu > /rust-target ;; \
        *) echo "Unsupported target platform linux/$TARGETARCH: build for linux/amd64 or linux/arm64" >&2; exit 1 ;; \
    esac
RUN if [ "$BUILDARCH" != "$TARGETARCH" ]; then \
        case "$TARGETARCH" in \
            amd64) packages="gcc-x86-64-linux-gnu libc6-dev-amd64-cross" ;; \
            arm64) packages="gcc-aarch64-linux-gnu libc6-dev-arm64-cross" ;; \
        esac \
        && apt-get update \
        && apt-get install -y --no-install-recommends $packages \
        && rm -rf /var/lib/apt/lists/* \
        && rustup target add "$(cat /rust-target)"; \
    fi
# Debian names its native gcc with the triplet too, so these settings also hold for a native build.
ENV CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc \
    CC_x86_64_unknown_linux_gnu=x86_64-linux-gnu-gcc \
    AR_x86_64_unknown_linux_gnu=x86_64-linux-gnu-ar \
    CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
    CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc \
    AR_aarch64_unknown_linux_gnu=aarch64-linux-gnu-ar
WORKDIR /src
# Dependencies build against placeholder sources first, so editing the code doesn't recompile every crate.
COPY Cargo.toml Cargo.lock ./
COPY core/Cargo.toml core/
COPY storage/Cargo.toml storage/
COPY telegram/Cargo.toml telegram/
COPY learn/core/Cargo.toml learn/core/
COPY learn/distiller/Cargo.toml learn/distiller/
COPY learn/graph/Cargo.toml learn/graph/
COPY learn/miner/Cargo.toml learn/miner/
# Cargo loads every workspace member, so the learn crates the bot doesn't use keep their placeholders.
RUN mkdir -p core/src storage/src telegram/src/bin learn/core/src learn/distiller/src learn/graph/src learn/miner/src \
    && touch core/src/lib.rs storage/src/lib.rs telegram/src/lib.rs \
    && touch learn/core/src/lib.rs learn/distiller/src/lib.rs learn/graph/src/lib.rs learn/miner/src/lib.rs \
    && echo 'fn main() {}' > telegram/src/main.rs \
    && echo 'fn main() {}' > telegram/src/bin/seed.rs \
    && cargo build --release --locked --target "$(cat /rust-target)" --package split-telegram --bin split-telegram \
    && rm -rf core/src storage/src telegram/src learn/core/src learn/graph/src
COPY core core
COPY storage storage
COPY telegram telegram
COPY learn/core learn/core
COPY learn/graph learn/graph
# The copied sources can be older than the placeholder build, so touch them or cargo keeps the placeholders.
RUN find core storage telegram learn/core learn/graph -name '*.rs' -exec touch {} + \
    && cargo build --release --locked --target "$(cat /rust-target)" --package split-telegram --bin split-telegram \
    && cp "target/$(cat /rust-target)/release/split-telegram" /split-telegram

# The cc image's default user is root, which the e2e sqlite sidecar relies on to share the database files.
FROM gcr.io/distroless/cc-debian12
WORKDIR /app
COPY --from=build /split-telegram ./split-telegram
ENTRYPOINT ["/app/split-telegram"]
