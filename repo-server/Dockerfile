# Build stage
FROM rust:1.78-bookworm AS builder

WORKDIR /app

# Install build dependencies
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    libsqlite3-dev \
    zlib1g-dev \
    && rm -rf /var/lib/apt/lists/*

# Copy Cargo files
COPY Cargo.toml Cargo.lock ./

# Create dummy source to cache dependencies
RUN mkdir src && echo "fn main() {}" > src/main.rs
RUN cargo build --release
RUN rm -rf src

# Copy actual source
COPY src ./src
COPY config.toml ./

# Build application
RUN cargo build --release

# Runtime stage
FROM debian:bookworm-slim

# Install runtime dependencies
RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl3 \
    libsqlite3-0 \
    zlib1g \
    runit \
    && rm -rf /var/lib/apt/lists/*

# Create user
RUN groupadd -r repo-server && useradd -r -g repo-server -s /bin/false -d /var/lib/repo-server repo-server

# Create directories
RUN mkdir -p /var/lib/repo-server/packages \
    /var/lib/repo-server/repodata \
    /var/lib/repo-server/gpg \
    /var/log/repo-server \
    /etc/repo-server \
    /etc/runit/sv/repo-server/log

# Copy binary
COPY --from=builder /app/target/release/repo-server /usr/local/bin/repo-server

# Copy config
COPY --from=builder /app/config.toml /etc/repo-server/config.toml

# Copy runit scripts
COPY runit/run /etc/runit/sv/repo-server/run
COPY runit/log/run /etc/runit/sv/repo-server/log/run

RUN chmod +x /etc/runit/sv/repo-server/run \
    /etc/runit/sv/repo-server/log/run

# Set permissions
RUN chown -R repo-server:repo-server /var/lib/repo-server /var/log/repo-server /etc/repo-server

# Expose port
EXPOSE 8080

# Health check
HEALTHCHECK --interval=30s --timeout=10s --start-period=40s --retries=3 \
    CMD curl -f http://localhost:8080/health || exit 1

# Run runit
CMD ["runsvdir", "/etc/runit/sv"]