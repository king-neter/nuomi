# Multi-stage build for api-server (Linux x86_64)
FROM rust:bookworm AS builder

WORKDIR /src

# Build release binary for api-server using cached workspace manifest
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates

RUN cargo build --release --package api-server --bin api-server

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates tzdata \
    && rm -rf /var/lib/apt/lists/* \
    && useradd -m -u 10001 appuser \
    && mkdir -p /app/logs \
    && chown -R appuser:appuser /app

ENV TZ=Asia/Shanghai
WORKDIR /app

COPY --from=builder /src/target/release/api-server /app/api-server
RUN chown appuser:appuser /app/api-server

USER appuser
EXPOSE 8080

CMD ["/app/api-server"]
