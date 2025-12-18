# # ==========================
# # Stage 1: Build the Rust binary
# # ==========================
# FROM rust:1.90.0-slim-bullseye AS builder

# WORKDIR /usr/src/app

# # Install dependencies for crates like openssl
# RUN apt-get update && apt-get install -y pkg-config libssl-dev protobuf-compiler && rm -rf /var/lib/apt/lists/*

# # Copy manifests first for caching
# COPY Cargo.toml Cargo.lock ./

# # Dummy main.rs to build dependencies
# RUN mkdir src && echo "fn main() {}" > src/main.rs
# RUN cargo build --release --locked
# RUN rm -rf src

# # Copy source code and build final release binary
# COPY . .
# RUN cargo build

# # Strip the binary to reduce size
# RUN strip target/release/iot-hub

# # ==========================
# # Stage 2: Minimal runtime
# # ==========================
# FROM debian:bullseye-slim AS runtime

# WORKDIR /app

# # Install runtime dependencies
# RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*

# # Copy the stripped binary
# COPY --from=builder /usr/src/app/target/debug/iot-hub ./

# # Expose your TCP listener port (e.g., 8090)
# EXPOSE 8090

# # Entrypoint
# ENTRYPOINT ["./iot-hub"]


# ==========================
# Stage 1: Build static binary
# ==========================
FROM rust:1.90.0-alpine AS builder

WORKDIR /app

RUN apk add --no-cache musl-dev openssl-dev protobuf-dev openssh-client pkgconfig

# ARG SSH_PRIVATE_KEY
# RUN mkdir /root/.ssh/
# RUN echo "${SSH_PRIVATE_KEY}" > /root/.ssh/id_rsa
# RUN chmod 400 /root/.ssh/id_rsa
# RUN touch /root/.ssh/known_hosts
# RUN ssh-keyscan bitbucket.org >> /root/.ssh/known_hosts

COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo "fn main() {}" > src/main.rs
RUN cargo build --release --locked
RUN rm -rf src

COPY . .
RUN cargo build --release --locked

# Strip symbols → reduces binary by 60–70%
RUN strip target/release/iot-hub

# ==========================
# Stage 2: Minimal runtime
# ==========================
FROM alpine:3.20 AS runtime

WORKDIR /app
COPY --from=builder /app/target/release/iot-hub ./iot-hub

EXPOSE 8090
ENTRYPOINT ["./iot-hub"]
