#!/bin/sh
set -eu

ln -sf /reglages/config.cjs "$CONFIG_DIR/config.js"
exec cross-seed "$@"
