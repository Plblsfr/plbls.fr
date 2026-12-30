#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../../.."
sudo apt-get update -q
sudo apt-get install -y -q --no-install-recommends squashfs-tools xvfb openbox
npm ci
node apps/estompe/linux/scripts/construire.mjs
xvfb-run -a sh -c 'openbox & exec node apps/estompe/linux/scripts/essai.mjs'
