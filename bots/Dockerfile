# syntax=docker/dockerfile:1.7
# Один Dockerfile на всех ботов: `--build-arg BOT=<name>`. Контекст сборки — корень репозитория
# (нужны go.work и libs/go).

ARG GO_IMAGE=golang:1.26-alpine

# ---------- build: все боты одним вызовом go ----------
# Стадия не зависит от BOT, поэтому compose собирает её один раз на все сервисы: общие библиотеки компилируются один раз, а в памяти
# одновременно живёт один процесс go, а не по одному на бота (восемь параллельных холодных сборок давали пик больше 10 ГБ). Берутся все
# каталоги bots/*, кроме шаблона (`_template`): новый бот подхватывается сам. `./bots/...` в go.work не работает: каждый бот — свой модуль.
FROM ${GO_IMAGE} AS build
WORKDIR /src
COPY go.work ./
COPY libs/go libs/go
COPY bots bots
RUN --mount=type=cache,target=/go/pkg/mod \
    --mount=type=cache,target=/root/.cache/go-build \
    pkgs=""; for d in bots/*/; do case "$d" in bots/_*) ;; *) pkgs="$pkgs ./${d%/}" ;; esac; done; \
    CGO_ENABLED=0 go build -p 2 -trimpath -ldflags="-s -w" -o /out/ $pkgs

# ---------- pick: бинарник одного бота ----------
FROM build AS pick
ARG BOT
RUN test -n "$BOT" && test -x "/out/$BOT" && cp "/out/$BOT" /out/bot

# ---------- dev: hot reload через air (docker-compose.dev.yml) ----------
FROM ${GO_IMAGE} AS dev
RUN go install github.com/air-verse/air@v1.67.4
WORKDIR /src
CMD ["air", "-c", "/src/bots/.air.toml"]

# ---------- runtime: не root ----------
FROM alpine:3.22 AS runtime
RUN adduser -D -H -u 10001 bot
COPY --from=pick /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=pick /out/bot /usr/local/bin/bot
USER bot
ENV HEALTH_ADDR=:8080
CMD ["bot"]
