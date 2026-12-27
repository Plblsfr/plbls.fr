# syntax=docker/dockerfile:1
FROM rust:1.99.0-slim-trixie AS chef
RUN cargo install cargo-chef --locked --version 0.1.78
WORKDIR /src

FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS build
COPY --from=planner /src/recipe.json recipe.json
RUN cargo chef cook --release --locked --recipe-path recipe.json -p estompe-dictee
COPY . .
RUN cargo build --release --locked -p estompe-dictee

FROM scratch AS moteur
ADD --unpack=true --checksum=sha256:dcf27991f0c4becbc631087df6bb7459ebd9a87cbf7d92d5fbd4c77a7ba61293 https://github.com/k2-fsa/sherpa-onnx/releases/download/v2.0.4/sherpa-onnx-v2.0.4-linux-x64-shared-no-tts-lib.tar.bz2 /

FROM gcr.io/distroless/cc-debian13:nonroot
ADD --chmod=755 --checksum=sha256:012e9321373af99021415e0b0eb3ec827b4be3153be6f30d9b448fe65e896e68 https://huggingface.co/csukuangfj2/sherpa-onnx-nemotron-3.5-asr-streaming-0.6b-560ms-int8-2026-06-11/resolve/ab43d895f5985b1bbab8b6eac8607fcdc05343f3/encoder.int8.onnx /app/modele/
ADD --chmod=755 --checksum=sha256:19f9c98fc6d0a2c33a65a43b36fdb2e914c26c0aa9764be3aebc502a1e982fb0 https://huggingface.co/csukuangfj2/sherpa-onnx-nemotron-3.5-asr-streaming-0.6b-560ms-int8-2026-06-11/resolve/ab43d895f5985b1bbab8b6eac8607fcdc05343f3/decoder.int8.onnx /app/modele/
ADD --chmod=755 --checksum=sha256:4101c7c679a0bc30483794b27a059e34e79232aa2068d78d51231a22c8b0d7ce https://huggingface.co/csukuangfj2/sherpa-onnx-nemotron-3.5-asr-streaming-0.6b-560ms-int8-2026-06-11/resolve/ab43d895f5985b1bbab8b6eac8607fcdc05343f3/joiner.int8.onnx /app/modele/
ADD --chmod=755 --checksum=sha256:729cc103155bafa785f9cd45746cd41cabe97eab7182fc04d594129587958f8a https://huggingface.co/csukuangfj2/sherpa-onnx-nemotron-3.5-asr-streaming-0.6b-560ms-int8-2026-06-11/resolve/ab43d895f5985b1bbab8b6eac8607fcdc05343f3/tokens.txt /app/modele/
COPY --from=moteur /sherpa-onnx-v2.0.4-linux-x64-shared-no-tts-lib/lib/libonnxruntime.so /sherpa-onnx-v2.0.4-linux-x64-shared-no-tts-lib/lib/libsherpa-onnx-c-api.so /app/lib/
ADD --chmod=755 --checksum=sha256:2ab44b68365473c112f5092211a38f231cb23e50de68b75a13369adbd76a74df https://raw.githubusercontent.com/OpenMDW/openmdw/b26b32b34ad2edcc29a7707abb68dcfb25a538c1/1.1/LICENSE.OpenMDW-1.1 /app/licences/nemotron/
ADD --chmod=755 --checksum=sha256:cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30 https://raw.githubusercontent.com/k2-fsa/sherpa-onnx/v2.0.4/LICENSE /app/licences/sherpa-onnx/
ADD --chmod=755 --checksum=sha256:2f07c72751aed99790b8a4869cf2311df85a860b22ded05fa22803587a48922c https://raw.githubusercontent.com/microsoft/onnxruntime/v1.28.2/LICENSE /app/licences/onnxruntime/
COPY api/estompe/dictee/MODELE.md /app/licences/nemotron/
COPY --from=build /src/target/release/dictee /app/dictee
COPY plbls.env /etc/plbls.env
EXPOSE 8080
ENTRYPOINT ["/app/dictee"]
