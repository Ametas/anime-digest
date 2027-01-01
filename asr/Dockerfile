# syntax=docker/dockerfile:1.7
ARG RUST_IMAGE=rust:1.97-slim-bookworm
FROM ${RUST_IMAGE} AS weights
WORKDIR /weights
# Веса лежат в репозитории (`models/`): сборка не зависит от чужих серверов. Суммы сверяет `sha256sum`, с манифестом сайта их держит
# равными `web/scripts/speech-assets.test.mjs`.
COPY models/en-ru-uk.tzf.gz asr.tzf.gz
COPY models/silero_vad.onnx.gz vad.onnx.gz
RUN printf '%s\n' \
    '5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53  asr.tzf.gz' \
    '4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13  vad.onnx.gz' | sha256sum -c -
RUN gzip -d *.gz && chmod 0444 asr.tzf vad.onnx

FROM ${RUST_IMAGE} AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src src
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/app/target \
    cargo build --release --locked && cp target/release/neksa-asr /bin/asr

FROM debian:bookworm-slim
WORKDIR /opt/asr
COPY --from=weights /weights/ ./
COPY --from=build /bin/asr /usr/local/bin/asr
COPY licenses/ licenses/
USER 10001:10001
ENTRYPOINT ["asr"]
