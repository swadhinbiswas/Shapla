# Build: docker build -t shapla:latest .
# Run:   docker run -it --rm shapla:latest          (offline demo)
#        docker run -it --rm -v "$PWD:/data" shapla:latest --data-dir /data
FROM rust:1.100-slim-bookworm AS builder
WORKDIR /src
RUN apt-get update && apt-get install -y --no-install-recommends \
        pkg-config libsqlite3-dev libssl-dev ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY . .
RUN cargo build --release --workspace --all-features

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
        ca-certificates libsqlite3-0 ncurses-base \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /src/target/release/shapla-app /usr/local/bin/shapla
COPY README.md /usr/share/doc/shapla/README.md
ENV TERM=xterm-256color
ENV RUST_LOG=info
WORKDIR /data
ENTRYPOINT ["shapla"]
CMD ["--demo"]
