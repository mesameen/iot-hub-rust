BINARY=iot-hub
IMAGE=iot-hub:latest
CHARTS_PATH=./charts
APP_NAME=iot-hub

run: fmt
	POD_NAME=hello cargo run

build:
	cargo build

test:
	cargo test

check:
	cargo check

fmt:
	cargo fmt --all

dockerbuild:
	docker build --build-arg APP_NAME=${APP_NAME} -t ${IMAGE} .
# 	@echo "Switching Docker to Minikube env.."
# 	eval $$(minikube docker-env) && \
# 	echo "Building Docker image '${IMAGE}'.." && \
# 	docker build --build-arg APP_NAME=${APP_NAME} -t ${IMAGE} .

dockerrun:
	docker run -it --rm ${BINARY}:latest

deploy: 
	@echo "Setting kubectl context to minikube..." && \
	kubectl config use-context minikube && \
	echo "Upgrading Helm release '${BINARY}'.." && \
	helm upgrade --install --force --recreate-pods ${BINARY} ${CHARTS_PATH} \
		--set image.repository=${BINARY} \
		--set image.tag=latest \
		--set image.pullPolicy=IfNotPresent

dockerclean:
	eval $$(minikube docker-env) && docker rmi -f ${IMAGE} || true

