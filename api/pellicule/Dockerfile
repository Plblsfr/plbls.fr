# Contexte de build = racine du dépôt (docker build -f api/pellicule/Dockerfile .), fichiers envoyés : ../../.dockerignore.
# Rust : version de ../../rust-toolchain.toml.
FROM rust:1.99.0-slim-trixie AS chef
RUN cargo install cargo-chef --locked --version 0.1.78
WORKDIR /src

FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS build
COPY --from=planner /src/recipe.json recipe.json
RUN cargo chef cook --release --locked --recipe-path recipe.json -p pellicule
COPY . .
RUN cargo build --release --locked -p pellicule

FROM debian:trixie-slim
RUN apt-get update \
  && apt-get install -y --no-install-recommends ca-certificates ffmpeg libimage-exiftool-perl libheif-examples libheif-plugin-libde265 libheif-plugin-dav1d \
  && rm -rf /var/lib/apt/lists/* \
  && useradd --system --uid 65532 --no-create-home pellicule \
  && mkdir -p /data/envois && chown 65532 /data/envois
COPY --from=build /src/target/release/pellicule /app/pellicule
COPY plbls.env /etc/plbls.env
USER 65532
EXPOSE 8080
ENTRYPOINT ["/app/pellicule"]
