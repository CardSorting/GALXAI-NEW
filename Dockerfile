# [LAYER: INFRASTRUCTURE]
FROM rust:1.88-bookworm AS builder

WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY HEAV3NS-MICRO/Cargo.toml HEAV3NS-MICRO/Cargo.lock ./HEAV3NS-MICRO/
COPY HEAV3NS-PRESS/Cargo.toml HEAV3NS-PRESS/Cargo.lock ./HEAV3NS-PRESS/
COPY src ./src
COPY tests ./tests
COPY HEAV3NS-MICRO/src ./HEAV3NS-MICRO/src
COPY HEAV3NS-PRESS/src ./HEAV3NS-PRESS/src
COPY HEAV3NS-PRESS/templates ./HEAV3NS-PRESS/templates

RUN cargo build --release --bin galxai

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd -r -u 10001 -m galxai

WORKDIR /var/lib/galxai
COPY --from=builder /app/target/release/galxai /usr/local/bin/galxai

ENV GALXAI_BIND=0.0.0.0:8080
ENV GALXAI_DATA_DIR=/var/lib/galxai/data
ENV GALXAI_RUNTIME=heav3ns

RUN mkdir -p /var/lib/galxai/data && chown -R galxai:galxai /var/lib/galxai
USER galxai

EXPOSE 8080

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8080/healthz || exit 1

ENTRYPOINT ["/usr/local/bin/galxai", "serve"]
