# syntax=docker/dockerfile:1
# Web build of Story Creator DX: wasm client + Axum server in one image.

FROM rust:1-trixie AS builder
RUN apt-get update \
    && apt-get install -y --no-install-recommends curl unzip pkg-config \
    && rm -rf /var/lib/apt/lists/*
RUN rustup target add wasm32-unknown-unknown \
    && curl -sSL https://dioxus.dev/install.sh | bash -s v0.7.12
ENV PATH="/root/.cargo/bin:${PATH}"
WORKDIR /app
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    dx build --web --package web --release --force-sequential \
    && mkdir -p /app/dist \
    && cp -r /app/target/dx/web/release/web /app/dist/web

FROM debian:trixie-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        ffmpeg ca-certificates fontconfig fonts-dejavu-core \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /app/dist/web/ ./
ENV IP=0.0.0.0 \
    PORT=8080 \
    STORY_CREATOR_DATA_DIR=/data
VOLUME ["/data"]
EXPOSE 8080
CMD ["./server"]
