#!/usr/bin/env bash
set -euo pipefail

nom="${1:?usage : $0 <nom> <image>}"
image="${2:?usage : $0 <nom> <image>}"
pg="essai-$nom-pg-$$"
api="essai-$nom-$$"
trap 'docker rm -f "$api" "$pg" >/dev/null 2>&1 || true' EXIT

attendre() {
  local limite="$1" chemin="$2"
  timeout "$limite" sh -c "until docker run --rm --network container:$api postgres:17-alpine wget -qO- http://127.0.0.1:8080$chemin; do sleep 1; done" \
    || { docker logs "$api"; exit 1; }
}

page_ok() {
  [ -d node_modules/@playwright/test ] || npm ci --no-audit --no-fund
  [ -n "${CHROMIUM_PATH:-}" ] || npm exec --workspace web/plbls -- playwright install --with-deps --only-shell chromium
  node scripts/ci-essai-page.mjs "http://$(docker port "$1" 8080/tcp | head -n 1)" "${@:2}" || { docker logs "$api"; exit 1; }
}

case "$nom" in
  security|aegis)
    echo "$nom : pas d'essai de démarrage"
    exit 0
    ;;
  web)
    docker run -d --name "$api" -p 127.0.0.1::8080 "$image"
    attendre 30 /
    page_ok "$api" web/plbls/plateforme/docker/40-estompe-config.sh
    chemin=$(sed -n 's/^PELLICULE_APP_CHEMIN=//p' plbls.env)
    node scripts/ci-essai-page.mjs "http://$(docker port "$api" 8080/tcp | head -n 1)$chemin/" || { docker logs "$api"; exit 1; }
    apps/estompe/windows/scripts/check-installer.sh "$api"
    apps/estompe/android/scripts/check-apk.sh "$api"
    docker exec "$api" wget -q -O /dev/null http://127.0.0.1:8080/updates/Estompe.dmg
    docker exec "$api" wget -q -O /dev/null http://127.0.0.1:8080/updates/mac.json
    docker exec "$api" wget -q -O /dev/null http://127.0.0.1:8080/updates/linux.json
    docker exec "$api" wget -q -O /dev/null http://127.0.0.1:8080/updates/Plbls.AppImage
    docker exec "$api" wget -q -O /dev/null "http://127.0.0.1:8080$chemin/mediapipe/selfie_segmenter_landscape.tflite"
    docker exec "$api" wget -q -O /dev/null "http://127.0.0.1:8080$chemin/voyages/plan-ign.json"
    exit 0
    ;;
  estompe-dictee)
    docker run -d --name "$api" --read-only --cap-drop ALL --network none "$image"
    attendre 90 /healthz
    exit 0
    ;;
  regie)
    docker run -d --name "$api" --env-file deploy/applis/.env.example "$image"
    attendre 60 /healthz
    exit 0
    ;;
  recyclarr)
    reglages=$(docker run --rm -e REGIE_RADARR_URL=http://127.0.0.1:7878 -e REGIE_SONARR_URL=http://127.0.0.1:8989 \
      -e RADARR_API_KEY=essai -e SONARR_API_KEY=essai "$image" config list local) || { echo "$reglages"; exit 1; }
    echo "$reglages"
    grep -q '1 Radarr and 1 Sonarr' <<<"$reglages"
    exit 0
    ;;
  cross-seed)
    docker run -d --name "$pg" --entrypoint node -v "$PWD/scripts/ci-essai-cross-seed.mjs:/essai.mjs:ro" "$image" /essai.mjs
    docker run -d --name "$api" --network "container:$pg" --user 1000:1000 --tmpfs /config:uid=1000,gid=1000 \
      -e REGIE_PROWLARR_URL=http://127.0.0.1:9696 -e REGIE_QBITTORRENT_URL=http://127.0.0.1:9696 \
      -e PROWLARR_API_KEY=essai -e QBIT_USER=essai -e 'QBIT_PASSWORD=p@s/%' "$image" daemon
    timeout 60 sh -c "until docker exec $api wget -qO- http://127.0.0.1:2468/api/ping; do sleep 1; done" || { docker logs "$api"; exit 1; }
    exit 0
    ;;
  keycloak)
    docker run -d --name "$pg" -e POSTGRES_PASSWORD=postgres -e POSTGRES_DB=keycloak postgres:17-alpine
    timeout 60 sh -c "until docker exec $pg pg_isready -h 127.0.0.1; do sleep 1; done"
    docker run -d --name "$api" --network "container:$pg" -e KC_BOOTSTRAP_ADMIN_USERNAME=essai -e KC_BOOTSTRAP_ADMIN_PASSWORD=essai \
      -e KC_DB_URL=jdbc:postgresql://127.0.0.1:5432/keycloak -e KC_DB_USERNAME=postgres -e KC_DB_PASSWORD=postgres \
      -e KC_HOSTNAME=http://127.0.0.1:8080 -e KC_HTTP_ENABLED=true "$image" start --import-realm
    connexion="/realms/default/protocol/openid-connect/auth?client_id=account-console&response_type=code&scope=openid"
    connexion+="&redirect_uri=http://127.0.0.1:8080/realms/default/account/&code_challenge_method=S256&code_challenge=$(printf 'a%.0s' {1..43})"
    page=$(attendre 180 "'$connexion'") || { echo "$page"; exit 1; }
    feuilles=$(grep -oE '/resources/[^"]+/login/plbls-theme/[^"]+\.css' <<<"$page") || { echo "$page"; exit 1; }
    for feuille in $feuilles; do attendre 10 "$feuille" >/dev/null; done
    grep -q tokens.min.css <<<"$feuilles"
    exit 0
    ;;
esac

options=()
utilisateur=postgres
case "$nom" in
  entracte) options=(-e ENTRACTE_STREAM_SECRET= -e ENTRACTE_TRANSCODE_MODE=vaapi) ;;
  tirelire) options=(-e "TIRELIRE_CHIFFREMENT_CLE=$(openssl rand -base64 32)") ;;
  pellicule)
    options=(-e "PELLICULE_CHIFFREMENT_CLE=$(openssl rand -base64 32)"
      -e PELLICULE_S3_ENDPOINT=http://127.0.0.1:9000 -e PELLICULE_S3_REGION=us-east-1 -e PELLICULE_S3_BUCKET=pellicule)
    ;;
  taniere) options=(-e "GATEWAY_INTERNE_TOKEN=$(openssl rand -hex 32)" -e "TANIERE_TOKEN=$(openssl rand -hex 32)") ;;
  sentinelle)
    utilisateur=sentinelle
    options=(-e SENTINELLE_DATABASE_PASSWORD=postgres)
    ;;
esac

docker run -d --name "$pg" -p 127.0.0.1::8080 -e POSTGRES_USER="$utilisateur" -e POSTGRES_PASSWORD=postgres -e POSTGRES_DB="$nom" postgres:17-alpine
timeout 60 sh -c "until docker exec $pg pg_isready -U $utilisateur -h 127.0.0.1; do sleep 1; done"
docker run -d --name "$api" --network "container:$pg" --env-file deploy/applis/.env.example \
  -e DATABASE_URL='postgres://127.0.0.1:5432?sslmode=disable' -e DATABASE_USER=postgres -e DATABASE_PASSWORD=postgres "${options[@]}" "$image"
attendre 60 /readyz

case "$nom" in
  estompe) ;;
  entracte)
    docker exec "$api" ffprobe -version >/dev/null
    timeout 60 sh -c "until docker logs $api 2>&1 | grep -q 'repli sur le CPU'; do sleep 1; done" || { docker logs "$api"; exit 1; }
    ;;
  *)
    [ "$(docker exec "$pg" psql -U "$utilisateur" -d "$nom" -Atc 'SELECT count(*) FROM _sqlx_migrations WHERE version = 1 AND success')" = 1 ] || { docker logs "$api"; exit 1; }
    ;;
esac

case "$nom" in vigie|taniere) page_ok "$pg" ;; esac
