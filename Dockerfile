# syntax=docker/dockerfile:1.6

# ---------- Builder ----------
FROM rust:1.90-alpine AS builder

RUN apk add --no-cache musl-dev

WORKDIR /build

# Cache deps layer: copy manifests first.
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src && echo 'fn main(){}' > src/main.rs \
 && cargo build --release \
 && rm -rf src

# Real source + tests.
COPY src ./src
COPY tests ./tests

# Touch main so cargo rebuilds with the real code.
RUN touch src/main.rs && cargo build --release

# ---------- Runtime ----------
FROM alpine:3.20

RUN adduser -D -u 1000 tar
WORKDIR /work
USER tar

COPY --from=builder /build/target/release/tar-inspect /usr/local/bin/tar-inspect

ENTRYPOINT ["/usr/local/bin/tar-inspect"]
CMD ["--help"]
