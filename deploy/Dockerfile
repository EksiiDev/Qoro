# Multi-stage minimal build for qoro-server
FROM rust:1-slim-bookworm AS builder

WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY crates/qoro-protocol crates/qoro-protocol
COPY crates/qoro-server crates/qoro-server

# Create minimal workspace stubs for non-server members so cargo resolves workspace cleanly
RUN mkdir -p crates/qoro-core/src crates/qoro-cli/src && \
    printf '[package]\nname = "qoro-core"\nversion = "0.1.0"\nedition = "2021"\n' > crates/qoro-core/Cargo.toml && \
    touch crates/qoro-core/src/lib.rs && \
    printf '[package]\nname = "qoro-cli"\nversion = "0.1.0"\nedition = "2021"\n' > crates/qoro-cli/Cargo.toml && \
    printf 'fn main() {}\n' > crates/qoro-cli/src/main.rs && \
    cargo build --release --locked -p qoro-server && \
    strip /build/target/release/qoro-server

FROM debian:bookworm-slim

RUN apt-get update && \
    apt-get install -y --no-install-recommends ca-certificates libcap2-bin && \
    rm -rf /var/lib/apt/lists/* && \
    useradd --system --no-create-home --shell /usr/sbin/nologin qoro

COPY --from=builder /build/target/release/qoro-server /usr/local/bin/qoro-server
RUN setcap 'cap_net_bind_service=+ep' /usr/local/bin/qoro-server

USER qoro
ENV QORO_HTTP_BIND=0.0.0.0:8080
ENV QORO_UDP_BIND=0.0.0.0:443

EXPOSE 8080/tcp
EXPOSE 443/udp

HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
    CMD ["/usr/local/bin/qoro-server", "--healthcheck"]

ENTRYPOINT ["/usr/local/bin/qoro-server"]
