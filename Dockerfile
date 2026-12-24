FROM rust:bookworm AS build
WORKDIR /src
COPY Cargo.lock Cargo.toml ./
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config g++ libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev libx11-dev
COPY apps/client/ apps/client/
COPY assets/kestrel.glb assets/
COPY assets/foley/ assets/foley/
COPY assets/models/environment/ assets/models/environment/
COPY docs/ui/qingmo-dawn.png docs/ui/
COPY crates/ crates/
COPY apps/server/ apps/server/
RUN cargo build --locked --release -p server -p client --bins

FROM debian:trixie-slim AS base
RUN apt-get update && apt-get install -y --no-install-recommends libasound2t64 libudev1 libwayland-client0 && rm -rf /var/lib/apt/lists/*
ENV SWORDMAN_BIND=0.0.0.0:8080
USER 65532:65532
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/server"]

FROM base AS prebuilt
COPY --chmod=755 target/deploy/server /usr/local/bin/server
COPY --chmod=755 target/deploy/swordman /usr/local/bin/swordman

FROM base AS source
COPY --chmod=755 --from=build /src/target/release/server /usr/local/bin/server
COPY --chmod=755 --from=build /src/target/release/swordman /usr/local/bin/swordman
