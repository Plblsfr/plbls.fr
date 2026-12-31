#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../../.."
clang=21
suite="$(. /etc/os-release && echo "$VERSION_CODENAME")"
curl -fsSL https://apt.llvm.org/llvm-snapshot.gpg.key | sudo tee /etc/apt/trusted.gpg.d/llvm.asc > /dev/null
echo "deb https://apt.llvm.org/$suite/ llvm-toolchain-$suite-$clang main" | sudo tee /etc/apt/sources.list.d/llvm.list > /dev/null
sudo apt-get update -q
sudo apt-get install -y -q --no-install-recommends squashfs-tools xvfb openbox "clang-$clang" "libclang-$clang-dev" libpipewire-0.3-dev libglib2.0-dev libva-dev
export PATH="/usr/lib/llvm-$clang/bin:$PATH" LIBCLANG_PATH="/usr/lib/llvm-$clang/lib"
npm ci
node apps/estompe/linux/scripts/construire.mjs
cargo +stable test --locked --manifest-path apps/estompe/linux/partage/Cargo.toml --target-dir target/partage-linux --release
xvfb-run -a sh -c 'openbox & exec node apps/estompe/linux/scripts/essai.mjs'
