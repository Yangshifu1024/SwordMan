FROM rust:bookworm AS build
WORKDIR /src
COPY Cargo.lock Cargo.toml ./
# Cargo resolves every workspace manifest, but the server builds only simulation + transport.
COPY apps/admin/Cargo.toml apps/admin/
COPY apps/client/Cargo.toml apps/client/
COPY apps/server/ apps/server/
COPY crates/ crates/
RUN cargo build --locked --release -p server

FROM debian:trixie-slim AS base
ENV SWORDMAN_BIND=127.0.0.1:8080
# Host 模式下非 root 用户监听 443，仅赋予服务程序绑定低端口的能力。
RUN apt-get update && apt-get install -y --no-install-recommends libcap2-bin \
    && apt-get clean && rm -rf /var/lib/apt/lists/*
ENTRYPOINT ["/usr/local/bin/server"]

FROM base AS prebuilt
COPY --chmod=755 target/deploy/server /usr/local/bin/server
RUN setcap cap_net_bind_service=ep /usr/local/bin/server
USER 65532:65532

FROM base AS source
COPY --chmod=755 --from=build /src/target/release/server /usr/local/bin/server
RUN setcap cap_net_bind_service=ep /usr/local/bin/server
USER 65532:65532
