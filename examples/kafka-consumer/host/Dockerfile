FROM rust:1-bookworm AS builder
RUN apt-get update && apt-get install -y cmake llvm-dev libclang-dev && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY Cargo.toml ./
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /src/target/release/ingest-demo /usr/local/bin/ingest-demo
ENTRYPOINT ["/usr/local/bin/ingest-demo"]