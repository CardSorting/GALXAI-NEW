# [LAYER: INFRASTRUCTURE]
FROM rust:1.88-bookworm AS builder

WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY tests ./tests
COPY HEAV3NS-MICRO ./HEAV3NS-MICRO
COPY HEAV3NS-PRESS ./HEAV3NS-PRESS

RUN cargo build --release --bin galxai

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl bubblewrap \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home --home-dir /var/lib/galxai galxai \
    && mkdir -p /var/lib/galxai/data \
    && chown -R galxai:galxai /var/lib/galxai

COPY --from=builder /app/target/release/galxai /usr/local/bin/galxai

USER galxai
WORKDIR /var/lib/galxai

ENV GALXAI_BIND=0.0.0.0:8080
ENV GALXAI_DATA_DIR=/var/lib/galxai/data
ENV GALXAI_RUNTIME=heav3ns
ENV GALXAI_WORKERS=4

EXPOSE 8080
VOLUME ["/var/lib/galxai/data"]

HEALTHCHECK --interval=15s --timeout=3s --start-period=5s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8080/healthz || exit 1

ENTRYPOINT ["/usr/local/bin/galxai", "serve"]

