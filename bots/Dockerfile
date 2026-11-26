# syntax=docker/dockerfile:1.7
# Один Dockerfile на всех ботов: `--build-arg BOT=<name>`. Контекст сборки — корень репозитория
# (нужны go.work и libs/go).

ARG GO_IMAGE=golang:1.26-alpine

# ---------- build ----------
FROM ${GO_IMAGE} AS build
ARG BOT
WORKDIR /src
COPY go.work ./
COPY libs/go libs/go
COPY bots bots
RUN --mount=type=cache,target=/go/pkg/mod \
    --mount=type=cache,target=/root/.cache/go-build \
    test -n "$BOT" && CGO_ENABLED=0 go build -trimpath -ldflags="-s -w" -o /out/bot ./bots/${BOT}

# ---------- dev: hot reload через air (docker-compose.dev.yml) ----------
FROM ${GO_IMAGE} AS dev
RUN go install github.com/air-verse/air@v1.67.4
WORKDIR /src
CMD ["air", "-c", "/src/bots/.air.toml"]

# ---------- runtime: не root ----------
FROM alpine:3.22 AS runtime
RUN adduser -D -H -u 10001 bot
COPY --from=build /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=build /out/bot /usr/local/bin/bot
USER bot
ENV HEALTH_ADDR=:8080
CMD ["bot"]
