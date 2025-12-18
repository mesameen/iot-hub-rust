# iot-hub

iot-hub is a lightweight Rust TCP gateway service for IoT devices. It listens for device TCP connections, authenticates devices via an external gRPC-based iot-hub-service, parses device payloads (via pluggable parsers), routes/publishes device data to backend services, and manages device commands and acknowledgements.

## Table of contents

- About
- Key features
- Architecture & components
- Quick start (build & run)
- Configuration
- Docker
- Kubernetes / Helm
- Development
- Protobufs / gRPC
- Tests
- Troubleshooting
- Contact

## About

This repository implements the device-facing gateway. It focuses on connection lifecycle, parsing binary/text device protocols, validating CRCs, sending acknowledgements when required, and publishing device messages to an external iot-hub-service (gRPC).

## Key features

- TCP server listening for device connections (configurable address)
- Pluggable parser architecture (parsers in `src/parsers`) to support multiple manufacturer protocols
- Device authentication and command/response orchestration via a gRPC iot-hub-service
- Connection event handling and internal event channel for connection lifecycle
- Config-driven (config.toml)

## Architecture & components

- `src/main.rs` – program entrypoint. Loads config, initializes logger, spins up the `IotServer` and connection event listener.
- `src/service/server.rs` – TCP server implementation and connection handlers.
- `src/service/client.rs` – client connection wrapper; handles write/send and per-client state.
- `src/grpc/*` – gRPC client and repository traits to talk to the iot-hub-service (authentication, publish data, commands).
- `src/parsers/*` – protocol parsers (e.g., teltonika, ruptela, jimiiot) to extract IMEI, compute/verify CRC, ACKs, and parse data types.
- `config.toml` – default configuration values used by the application.
- `Dockerfile`, `Makefile`, `charts/` – Docker and Helm packaging / deployment artifacts.

## Quick start (build & run)

Prerequisites

- Rust toolchain (rustup + cargo)
- Optional: Docker and Helm for container and k8s deployment

Build and run locally

```bash
# build
cargo build

# run (uses config.toml in repo root)
make run
```

You can also run directly with cargo:

```bash
cargo run --release
```

The server listens on the address configured under `[server].address` (default: `localhost:8090`).

## Configuration

Default configuration is under `config.toml` (example values):

- `[common]`
	- `app_name` – application name
	- `parser_type` – default parser (e.g., GENERIC)

- `[server]`
	- `address` – TCP listener address (host:port)
	- `read_buffer_size` – read buffer size in bytes
	- `idle_timeout_secs` – disconnect idle clients after this many seconds
	- `max_clients` – maximum concurrent clients (used for planning)

- `[events]`
	- `channel_capacity` – capacity for internal connection event channel

- `[logging]`
	- `level` – logging level (info, debug, warn, error)

- `[iot_hub_service]`
	- `address` – gRPC address of the iot-hub-service
	- `no_of_connections` – connection pool size
	- `is_local` – boolean; true when running local testing mock

Edit `config.toml` to suit your environment. The app uses the config loader in `src/config`.

## Docker

Build image (uses Makefile helper):

```bash
make dockerbuild
```

Run the container (example):

```bash
docker run -it --rm iot-hub:latest
```

The provided `Dockerfile` builds a static release binary (multi-stage) and exposes port `8090` by default.

## Kubernetes / Helm

A Helm chart lives in `charts/`. To deploy to a cluster (e.g., Minikube) using the Makefile helper:

```bash
# build image into minikube's docker
make dockerbuild

# deploy/upgrade the helm release
make deploy
```

See `charts/templates` for service, deployment, hpa and ingress configuration.

## Development

Repository layout (top-level):

- `src/` – main Rust sources
	- `config/` – configuration loader & structures
	- `grpc/` – gRPC connection, repo traits, and service client
	- `parsers/` – protocol parsers for different devices
	- `service/` – server & client connection logic
	- `model/` – shared models and domain types
	- `util/` – utility helpers
- `api/` – protobuf definitions (used by tonic/prost build)
- `charts/` – Helm chart

Coding tips

- Parsers implement a common trait used by `service` to extract IMEI, check CRC, form ACKs, and map to `DeviceDataType`.
- The server stores a map of active clients in memory; be mindful when simulating large numbers of clients.

## Protobufs / gRPC

Protobuf files live under `api/protos` (and subfolders like `auth/v1`, `data/v1`, `command/v1`, `common/v1`). The application uses `tonic`/`prost` and includes compiled protos at runtime via:

```rust
tonic::include_proto!("iot.auth.v1");
tonic::include_proto!("iot.common.v1");
tonic::include_proto!("iot.data.v1");
tonic::include_proto!("iot.command.v1");
```

The gRPC client code in `src/grpc` communicates with an external iot-hub-service implementing authentication, publishing device data, and issuing commands.

## Tests

Run unit/integration tests with:

```bash
make test
# or
cargo test
```

## Troubleshooting

- Logs: the project uses `tracing` + `tracing-subscriber`. Configure logging via the `logging` section in `config.toml`.
- Port in use: make sure nothing else binds to the configured TCP `address`.
- gRPC connectivity: ensure `iot_hub_service.address` is reachable from the host/container.

If you hit build issues related to native dependencies when building the Docker image (musl/openssl), ensure the build image has the required packages (see `Dockerfile` for required apk/apt packages).

## Contact

For questions or ownership: sandeep.meenuga@wiot360.com

