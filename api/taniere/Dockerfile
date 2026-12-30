FROM node:26-alpine AS web
WORKDIR /repo
COPY package.json package-lock.json tsconfig.base.json ./
COPY packages packages
COPY web/taniere web/taniere
COPY web/socle web/socle
COPY web/apps web/apps
COPY web/plbls/package.json web/plbls/
COPY .version .version
RUN npm ci --workspace web/taniere --workspace web/plbls --workspace packages/ui-svelte && npm run build --workspace web/taniere

FROM rust:1.99.0-slim-trixie AS chef
RUN cargo install cargo-chef --locked --version 0.1.78
WORKDIR /src

FROM chef AS planner
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY api api
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS build
COPY --from=planner /src/recipe.json recipe.json
RUN cargo chef cook --release --locked --recipe-path recipe.json -p taniere
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY api api
RUN cargo build --release --locked -p taniere

FROM debian:trixie-slim
RUN apt-get update \
  && apt-get install -y --no-install-recommends ca-certificates \
  && rm -rf /var/lib/apt/lists/* \
  && useradd --system --uid 65532 --no-create-home taniere
COPY --from=build /src/target/release/taniere /app/taniere
COPY --from=web /repo/web/taniere/dist /app/web
COPY plbls.env /etc/plbls.env
USER 65532
EXPOSE 8080 8081
ENTRYPOINT ["/app/taniere"]
