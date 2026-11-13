# syntax=docker/dockerfile:1
FROM rust:1-slim-bookworm AS builder
RUN apt-get update && \
    apt-get install -y --no-install-recommends g++ && \
    rm -rf /var/lib/apt/lists/*
WORKDIR /workspace

COPY Cargo.toml Cargo.lock ./
COPY data/bundled ./data/bundled
COPY packages ./packages
COPY crates ./crates
COPY apps ./apps
COPY services ./services

RUN cargo build --release --locked -p cloud-gateway

FROM debian:stable-slim AS runtime
RUN groupadd --gid 10001 polemos && \
    useradd --uid 10001 --gid 10001 --create-home --shell /usr/sbin/nologin polemos

COPY --from=builder /workspace/target/release/cloud-gateway /usr/local/bin/cloud-gateway

USER 10001:10001
ENV POLEMOS_GATEWAY_BIND=0.0.0.0:8080
EXPOSE 8080

HEALTHCHECK --interval=10s --timeout=3s --start-period=5s --retries=3 \
  CMD ["/usr/local/bin/cloud-gateway", "--healthcheck"]

ENTRYPOINT ["/usr/local/bin/cloud-gateway"]
