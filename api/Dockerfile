# syntax=docker/dockerfile:1.7

ARG RUST_IMAGE=rust:1.97-slim-bookworm

FROM golang:1.26-alpine AS cover
WORKDIR /src
COPY --from=go_lib /go.mod /go.sum ./
COPY --from=go_lib /mascots ./mascots
COPY --from=go_lib /digestcover ./digestcover
COPY --from=go_lib /cmd/digest-cover ./cmd/digest-cover
RUN --mount=type=cache,target=/go/pkg/mod CGO_ENABLED=0 go build -trimpath -o /digest-cover ./cmd/digest-cover

# ---------- chef: общая база с cargo-chef ----------
FROM ${RUST_IMAGE} AS chef
RUN cargo install cargo-chef --locked --version 0.1.78 \
    && rm -rf /usr/local/cargo/registry
WORKDIR /app

# ---------- planner: рецепт зависимостей ----------
FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

# ---------- builder ----------
# `target` и реестр crates лежат в кеше BuildKit и переживают пересборки: зависимости компилируются один раз, а наш крейт — инкрементально
# (профили в Cargo.toml). Бинарники копируются из кеша в /out внутри того же шага: содержимое кеша в слой образа не попадает.
# Профиль: `release` (по умолчанию) или `fast` (наш крейт с opt-level 1) — `API_CARGO_PROFILE` в .env.
FROM chef AS builder
ARG CARGO_PROFILE=release
COPY --from=planner /app/recipe.json recipe.json
RUN --mount=type=cache,id=anime-api-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=anime-api-target,target=/app/target,sharing=locked \
    cargo chef cook --profile "${CARGO_PROFILE}" --recipe-path recipe.json
COPY . .
RUN --mount=type=cache,id=anime-api-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=anime-api-target,target=/app/target,sharing=locked \
    cargo build --locked --profile "${CARGO_PROFILE}" --bin api --bin worker \
    && mkdir -p /out \
    && cp "target/${CARGO_PROFILE}/api" "target/${CARGO_PROFILE}/worker" /out/

# ---------- dev: hot reload (docker-compose.dev.yml) ----------
FROM chef AS dev
COPY --from=cover /digest-cover /usr/local/bin/
RUN cargo install cargo-watch --locked --version 8.5.3 && rm -rf /usr/local/cargo/registry
ENV CARGO_TARGET_DIR=/cache/target
CMD ["cargo", "watch", "-x", "run --bin api"]

# ---------- runtime ----------
# Без apt: CA-сертификаты берём из builder (понадобятся для HTTPS-запросов к Shikimori).
FROM debian:bookworm-slim AS runtime
COPY --from=cover /digest-cover /usr/local/bin/
RUN useradd --system --uid 10001 --no-create-home --shell /usr/sbin/nologin app
COPY --from=builder /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=builder /out/api /out/worker /usr/local/bin/
USER app
ENV PORT=8080
EXPOSE 8080
CMD ["api"]
