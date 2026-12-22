FROM rust:1-bookworm AS build
RUN apt-get update && apt-get install -y --no-install-recommends libwebp-dev libturbojpeg0-dev pkg-config && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY Cargo.toml Cargo.lock index.html ./
COPY src ./src
COPY cli ./cli
RUN cargo build --release --locked -j 2

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends libwebp7 libwebpmux3 libturbojpeg0 curl && rm -rf /var/lib/apt/lists/*
COPY --from=build /app/target/release/kunpeng-tinypng /usr/local/bin/kunpeng-tinypng
ENV OMP_NUM_THREADS=1 MALLOC_ARENA_MAX=2
USER 65534:65534
HEALTHCHECK --interval=30s --timeout=3s CMD curl -fsS http://127.0.0.1:37821/health || exit 1
ENTRYPOINT ["/usr/local/bin/kunpeng-tinypng"]
