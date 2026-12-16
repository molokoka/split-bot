# Compiles the bot inside Docker; the runtime image holds only the release binary.
# Bookworm, to link against the same glibc as the cc-debian12 runtime.
FROM rust:1.96-bookworm AS build
WORKDIR /src
# Dependencies build against placeholder sources first, so editing the code doesn't recompile every crate.
COPY Cargo.toml Cargo.lock ./
COPY core/Cargo.toml core/
COPY storage/Cargo.toml storage/
COPY telegram/Cargo.toml telegram/
RUN mkdir -p core/src storage/src telegram/src/bin \
    && touch core/src/lib.rs storage/src/lib.rs telegram/src/lib.rs \
    && echo 'fn main() {}' > telegram/src/main.rs \
    && echo 'fn main() {}' > telegram/src/bin/seed.rs \
    && cargo build --release --locked --package split-telegram --bin split-telegram \
    && rm -rf core/src storage/src telegram/src
COPY core core
COPY storage storage
COPY telegram telegram
# The copied sources can be older than the placeholder build, so touch them or cargo keeps the placeholders.
RUN find core storage telegram -name '*.rs' -exec touch {} + \
    && cargo build --release --locked --package split-telegram --bin split-telegram

# The cc image's default user is root, which the e2e sqlite sidecar relies on to share the database files.
FROM gcr.io/distroless/cc-debian12
WORKDIR /app
COPY --from=build /src/target/release/split-telegram ./split-telegram
ENTRYPOINT ["/app/split-telegram"]
