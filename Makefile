BINARY=iot-hub
IMAGE=iot-hub:latest

run:
	cargo run

build:
	cargo build

test:
	cargo test

check:
	cargo check

dockerbuild:
	docker build -t $(IMAGE) .

fmt:
	cargo fmt