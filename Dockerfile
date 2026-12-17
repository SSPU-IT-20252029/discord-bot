FROM rust:1.100-slim-bookworm AS builder

RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY Cargo.toml Cargo.lock ./

# Create dummy source for dependency caching
RUN mkdir src && echo "fn main() {}" > src/main.rs
RUN cargo build --release 2>/dev/null || true

# Copy real source and build
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl3 \
    procps \
    && rm -rf /var/lib/apt/lists/*

RUN groupadd -r -g 1000 botuser && useradd -r -s /bin/false -u 1000 -g botuser botuser

WORKDIR /app

COPY --from=builder /app/target/release/discord-verify-bot /app/discord-verify-bot

RUN mkdir -p /app/data && chown -R botuser:botuser /app

USER botuser

EXPOSE 8080

HEALTHCHECK --interval=30s --timeout=10s --start-period=5s --retries=3 \
    CMD pgrep -f discord-verify-bot || exit 1

ENTRYPOINT ["/app/discord-verify-bot"]