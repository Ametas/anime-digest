# syntax=docker/dockerfile:1.7

ARG RUST_IMAGE=rust:1.97-slim-bookworm

# ---------- chef: общая база с cargo-chef ----------
FROM ${RUST_IMAGE} AS chef
RUN cargo install cargo-chef --locked --version 0.1.78 \
    && rm -rf /usr/local/cargo/registry
WORKDIR /app

# ---------- planner: рецепт зависимостей ----------
FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

# ---------- builder: зависимости кешируются отдельным слоем ----------
FROM chef AS builder
COPY --from=planner /app/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json
COPY . .
RUN cargo build --release --bin api --bin worker

# ---------- dev: hot reload (docker-compose.dev.yml) ----------
FROM chef AS dev
RUN cargo install cargo-watch --locked --version 8.5.3 && rm -rf /usr/local/cargo/registry
ENV CARGO_TARGET_DIR=/cache/target
CMD ["cargo", "watch", "-x", "run --bin api"]

# ---------- runtime ----------
# Без apt: CA-сертификаты берём из builder (понадобятся для HTTPS-запросов к Shikimori).
FROM debian:bookworm-slim AS runtime
RUN useradd --system --uid 10001 --no-create-home --shell /usr/sbin/nologin app
COPY --from=builder /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=builder /app/target/release/api /app/target/release/worker /usr/local/bin/
USER app
ENV PORT=8080
EXPOSE 8080
CMD ["api"]
