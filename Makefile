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

fmt:
	cargo fmt

dockerbuild:
	docker build --build-arg APP_NAME=${APP_NAME} -t ${BINARY}:latest .

dockerrun:
	docker run -it --rm ${APP_NAME}:latest
