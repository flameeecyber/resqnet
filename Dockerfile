# Build stage
FROM rust:1.77-slim AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY static ./static
RUN cargo build --release

# Runtime stage
FROM debian:bookworm-slim
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/resqnet /usr/local/bin/resqnet
COPY --from=builder /app/static /app/static
EXPOSE 8080
CMD ["resqnet", "--addr", "0.0.0.0:8080", "--snapshot", "/app/data/resqnet-data.json"]
