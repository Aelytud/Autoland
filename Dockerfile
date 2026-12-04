# syntax=docker/dockerfile:1.7

FROM rust:1.100-bookworm AS builder
WORKDIR /src

# Cache crate downloads separately from workspace sources
COPY Cargo.toml Cargo.lock ./
COPY crates/eos-config/Cargo.toml crates/eos-config/Cargo.toml
COPY crates/eos-auth/Cargo.toml crates/eos-auth/Cargo.toml
COPY crates/eos-authentik/Cargo.toml crates/eos-authentik/Cargo.toml
COPY crates/eos-health/Cargo.toml crates/eos-health/Cargo.toml
COPY crates/eos-server/Cargo.toml crates/eos-server/Cargo.toml
COPY crates/eos-cli/Cargo.toml crates/eos-cli/Cargo.toml
RUN cargo fetch --locked

COPY crates crates
RUN cargo build --release --locked --bin eos

FROM gcr.io/distroless/cc-debian12:nonroot
WORKDIR /app
COPY --from=builder /src/target/release/eos /usr/local/bin/eos
USER 65532:65532
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/eos"]
CMD ["serve", "--config", "/etc/eos/eos.yaml"]
