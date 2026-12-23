# syntax=docker/dockerfile:1.7
# Multi-stage release build for clinic-api and clinic-worker (Rust 4-crate workspace)

FROM rust:1-slim-bookworm AS builder
WORKDIR /app

RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config libssl-dev ca-certificates \
    && rm -rf /var/lib/apt/lists/*

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates

RUN cargo build --release --locked --bins

FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home appuser

WORKDIR /app
COPY --from=builder /app/target/release/clinic-api /usr/local/bin/clinic-api
COPY --from=builder /app/target/release/clinic-worker /usr/local/bin/clinic-worker

USER appuser
EXPOSE 8080

CMD ["/usr/local/bin/clinic-api"]
