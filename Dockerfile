# syntax=docker/dockerfile:1

# ---- Stage 1: build the dashboard ------------------------------------------
FROM node:20-bookworm-slim AS frontend
WORKDIR /build/frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci
COPY frontend/ ./
RUN npm run build

# ---- Stage 2: build the operator binary ------------------------------------
FROM rust:bookworm AS builder
WORKDIR /build
# Cache the dependency graph separately from the workspace sources.
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN cargo build --locked --release -p trading-engine-cli

# ---- Stage 3: runtime ------------------------------------------------------
FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates tini \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --create-home --home-dir /app --shell /usr/sbin/nologin engine

WORKDIR /app
COPY --from=builder /build/target/release/trading-engine /usr/local/bin/trading-engine
COPY --from=frontend /build/frontend/dist /app/frontend/dist
COPY config.example.toml /app/config.toml

# The server hosts the built SPA from this directory and writes runtime state
# next to it. Mount /app/state as a volume so positions and the journal survive
# a container restart.
ENV FRONTEND_DIST=/app/frontend/dist \
    STATE_DIR=/app/state \
    LOG_DIR=/app/logs \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8080 \
    RUST_LOG=info

RUN mkdir -p /app/state /app/logs && chown -R engine:engine /app
USER engine

EXPOSE 8080
# `tini` reaps the process so Ctrl-C and `docker stop` behave.
ENTRYPOINT ["/usr/bin/tini", "--"]
CMD ["trading-engine", "serve", "/app/config.toml", "--host", "0.0.0.0", "--port", "8080"]
