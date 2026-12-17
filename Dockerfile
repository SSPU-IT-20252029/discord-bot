FROM --platform=$BUILDPLATFORM rust:1.100-slim-bookworm AS builder

ARG TARGETARCH

RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

RUN case "$TARGETARCH" in \
      amd64) echo "x86_64-unknown-linux-gnu" > /rust_target ;; \
      arm64) echo "aarch64-unknown-linux-gnu" > /rust_target \
             && apt-get update \
             && apt-get install -y gcc-aarch64-linux-gnu libc6-dev-arm64-cross \
             && rm -rf /var/lib/apt/lists/* \
             && rustup target add aarch64-unknown-linux-gnu ;; \
      *) echo "Unsupported arch: $TARGETARCH" && exit 1 ;; \
    esac

ENV CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc
ENV CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc
ENV PKG_CONFIG_ALLOW_CROSS=1

WORKDIR /app

COPY Cargo.toml Cargo.lock ./

RUN mkdir src && echo "fn main() {}" > src/main.rs
RUN cargo build --release --target "$(cat /rust_target)"

COPY src ./src
RUN touch src/main.rs && cargo build --release --target "$(cat /rust_target)"
RUN cp "/app/target/$(cat /rust_target)/release/discord-verify-bot" /app/discord-verify-bot

FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl3 \
    procps \
    && rm -rf /var/lib/apt/lists/*

RUN groupadd -g 1000 botuser && useradd -m -s /bin/false -u 1000 -g botuser botuser

WORKDIR /app

COPY --from=builder /app/discord-verify-bot /app/discord-verify-bot

# Create data dir but don't chown - volume mount will override permissions
# Host must ensure ./discord-bot-data is writable by UID 1000
RUN mkdir -p /app/data

USER botuser

EXPOSE 8080

HEALTHCHECK --interval=30s --timeout=10s --start-period=5s --retries=3 \
    CMD pgrep -f discord-verify-bot || exit 1

ENTRYPOINT ["/app/discord-verify-bot"]