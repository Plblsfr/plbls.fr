#!/usr/bin/env bash
set -euo pipefail

ln -sf /reglages/recyclarr.yml "$RECYCLARR_CONFIG_DIR/recyclarr.yml"
exec /entrypoint.sh "$@"
