# syntax=docker/dockerfile:1.7

FROM rust:1.100-bookworm AS builder
WORKDIR /src

# Cache crate downloads separately from workspace sources
COPY Cargo.toml Cargo.lock ./
COPY crates/autoland-config/Cargo.toml crates/autoland-config/Cargo.toml
COPY crates/autoland-auth/Cargo.toml crates/autoland-auth/Cargo.toml
COPY crates/autoland-authentik/Cargo.toml crates/autoland-authentik/Cargo.toml
COPY crates/autoland-health/Cargo.toml crates/autoland-health/Cargo.toml
COPY crates/autoland-server/Cargo.toml crates/autoland-server/Cargo.toml
COPY crates/autoland-cli/Cargo.toml crates/autoland-cli/Cargo.toml
RUN cargo fetch --locked

COPY crates crates
RUN cargo build --release --locked --bin autoland

FROM gcr.io/distroless/cc-debian12:nonroot
WORKDIR /app
COPY --from=builder /src/target/release/autoland /usr/local/bin/autoland
USER 65532:65532
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/autoland"]
CMD ["serve", "--config", "/etc/autoland/autoland.yaml"]
