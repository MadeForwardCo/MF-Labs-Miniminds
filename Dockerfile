# MF Labs – Miniminds — production image.
# Multi-stage: build the single Rust binary, ship it in a slim runtime.
# Works with Docker and with Kiri (libracoder/kiri), which speaks the
# Docker Engine API:  docker --context kiri build -t mf-labs-miniminds .
#
# Stage 1 — builder
FROM rust:1.100-slim AS builder
WORKDIR /build
# The repo pins its toolchain in rust-toolchain.toml; the builder honours it.
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY src ./src
RUN cargo build --release --locked \
    && cp target/release/miniminds /build/miniminds

# Stage 2 — runtime (the app is one static-ish binary + SQLite, nothing else)
FROM debian:bookworm-slim AS runtime
RUN useradd --system --create-home --uid 10001 miniminds \
    && mkdir -p /data \
    && chown miniminds:miniminds /data
COPY --from=builder /build/miniminds /usr/local/bin/miniminds
USER miniminds
ENV HOST=0.0.0.0 \
    PORT=8090 \
    DATA_DIR=/data
EXPOSE 8090
VOLUME ["/data"]
HEALTHCHECK --interval=30s --timeout=4s --start-period=5s \
    CMD bash -c 'exec 3<>/dev/tcp/127.0.0.1/8090 && printf "GET /api/health HTTP/1.0\r\n\r\n" >&3 && grep -q "\"ok\"" <&3' || exit 1
ENTRYPOINT ["/usr/local/bin/miniminds"]
