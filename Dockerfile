FROM rust:bookworm AS build
WORKDIR /src
COPY Cargo.lock Cargo.toml ./
# Cargo resolves every workspace manifest, but the server builds only simulation + transport.
COPY apps/client/Cargo.toml apps/client/
COPY apps/server/ apps/server/
COPY crates/ crates/
RUN cargo build --locked --release -p server

FROM debian:trixie-slim AS base
ENV SWORDMAN_BIND=0.0.0.0:8080
USER 65532:65532
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/server"]

FROM base AS prebuilt
COPY --chmod=755 target/deploy/server /usr/local/bin/server

FROM base AS source
COPY --chmod=755 --from=build /src/target/release/server /usr/local/bin/server
