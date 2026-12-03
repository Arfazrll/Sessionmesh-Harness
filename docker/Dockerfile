FROM rust:1.85-slim AS builder
WORKDIR /app
RUN apt-get update && apt-get install -y pkg-config && rm -rf /var/lib/apt/lists/*
COPY Cargo.toml ./
COPY crates ./crates
COPY migrations ./migrations
COPY benchmarks ./benchmarks
RUN cargo build --release -p sessionmesh-cli

FROM debian:bookworm-slim
RUN useradd -m -u 10001 sessionmesh && mkdir -p /data && chown -R sessionmesh:sessionmesh /data
COPY --from=builder /app/target/release/sessionmesh /usr/local/bin/sessionmesh
USER sessionmesh
ENV SESSIONMESH_HOST=0.0.0.0
ENV SESSIONMESH_PORT=4180
ENV SESSIONMESH_DATA_DIR=/data
EXPOSE 4180
ENTRYPOINT ["sessionmesh"]
CMD ["start"]
