FROM node:26-alpine AS web
WORKDIR /repo
COPY package.json package-lock.json tsconfig.base.json ./
COPY packages packages
COPY web/vigie web/vigie
RUN npm ci --workspace web/vigie --workspace packages/ui-svelte && npm run build --workspace web/vigie

FROM rust:1.99.0-slim-trixie AS chef
RUN cargo install cargo-chef --locked --version 0.1.78
WORKDIR /src

FROM chef AS planner
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY api api
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS build
COPY --from=planner /src/recipe.json recipe.json
RUN cargo chef cook --release --locked --recipe-path recipe.json -p vigie
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY api api
RUN cargo build --release --locked -p vigie

FROM debian:trixie-slim
RUN apt-get update \
  && apt-get install -y --no-install-recommends ca-certificates \
  && rm -rf /var/lib/apt/lists/* \
  && useradd --system --uid 65532 --no-create-home vigie
COPY --from=build /src/target/release/vigie /app/vigie
COPY --from=web /repo/web/vigie/dist /app/web
COPY plbls.env /etc/plbls.env
USER 65532
EXPOSE 8080
ENTRYPOINT ["/app/vigie"]
