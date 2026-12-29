# Commandes communes du monorepo. `just` seul liste les recettes.
# Seul point d'entrée de l'outillage : les recettes appellent npm, cargo, docker et les scripts des projets.
# npm : workspace à la racine (package.json, package-lock.json, .nvmrc) ; chaque projet a les scripts lint, check, test et build.
default:
    @just --list

# Projets npm (workspace racine, Node du .nvmrc) : un seul package-lock.json
install:
    npm ci

# Lint de tout le code non Rust : Biome (JS, TS, CSS, JSON), tailles de texte sous 12 px, shellcheck (scripts shell), ruff (Python), liens Markdown internes
lint: lint-js lint-shell lint-python lint-links

lint-js:
    npm run lint

lint-shell:
    scripts/lint-shell.sh

lint-python:
    ruff check .

lint-links:
    node scripts/check-links.mjs

# Types et cohérence : svelte-check (estompe), tsc (packages/ui), version de Node, copies de @plbls/ui
check:
    npm run check

build:
    npm run build

# Recopie packages/ui dans estompe et le thème Keycloak ; ui-check échoue si une copie diverge
ui-sync:
    npm run ui:sync

ui-check:
    npm run ui:check

# Tests qui ne demandent pas de base de données : vitest de tous les frontaux et de packages/ui, Rust de security et aegis
test: test-js test-security test-aegis

test-js:
    npm test

test-security:
    cargo test --locked -p auth-gateway

# aegis : tests unitaires ; les tests d'intégration demandent TEST_DATABASE_URL (et TEST_REDIS_URL pour le cache)
test-aegis:
    cargo test --locked -p aegis

test-ui:
    npm ci && npm test --workspace packages/ui

test-estompe-api:
    cargo test --locked $(scripts/estompe/paquets-cargo.sh)

# Demande aussi ffmpeg et ffprobe dans le PATH
test-entracte:
    cargo test --locked -p entracte

# Sablier : une base jetable par test (TEST_DATABASE_URL, sinon testcontainers) ; la file d'évènements demande TEST_REDIS_URL
test-sablier:
    cargo test --locked -p sablier

test-regie:
    cargo test --locked -p regie

# Tirelire : une base jetable par test (TEST_DATABASE_URL, sinon testcontainers) ; TIRELIRE_RELEVES_REELS=<dossier> lit aussi de vrais relevés PDF
test-tirelire:
    cargo test --locked -p tirelire

# Griffon : une base jetable par test (TEST_DATABASE_URL, sinon testcontainers)
test-griffon:
    cargo test --locked -p griffon

# Escale : une base jetable par test (TEST_DATABASE_URL, sinon testcontainers), services voisins simulés
test-escale:
    cargo test --locked -p escale

# Pellicule : une base jetable par test (TEST_DATABASE_URL, sinon testcontainers), S3 simulé ; ffmpeg et exiftool pour le traitement réel
test-pellicule:
    cargo test --locked -p pellicule

# Vigie : une base jetable par test (TEST_DATABASE_URL, sinon testcontainers)
test-vigie:
    cargo test --locked -p vigie

test-grenier:
    cargo test --locked -p grenier

test-sentinelle:
    cargo test --locked -p sentinelle

test-taniere:
    cargo test --locked -p taniere

# Reconstruit packages/ui/dist (non versionné)
build-ui:
    npm ci && npm run build --workspace packages/ui

# App Windows d'Estompe en développement (Vite + tauri dev), « Estompe Dev » : identifiant fr.plbls.estompe.dev, tourne à côté de l'app installée
estompe-windows-dev:
    cd apps/estompe/windows/src-tauri && ../../../../node_modules/.bin/tauri dev --config tauri.dev.conf.json

# Dépendances de dev de tous les projets, éphémères (deploy/docker-compose.dev.yml) : Postgres :5432 (postgres/postgres, une base
# par backend), Redis :6379, Keycloak :8180, Mailpit :8025/:1025, écho :8081, LiveKit :7880. Variables des backends : deploy/dev.env.
# Valhalla (profil escale) n'en fait pas partie : just escale-valhalla-dev
dev-up:
    docker compose -f deploy/docker-compose.dev.yml up -d --wait

dev-down:
    docker compose -f deploy/docker-compose.dev.yml down

# Valhalla (voyages d'Escale) sur 127.0.0.1:8002, tuiles gardées dans .dev/valhalla. Premier build de la France : plusieurs heures
# et 10 à 16 Go de RAM ; une région plus petite : VALHALLA_TILE_URLS=https://download.geofabrik.de/europe/france/bretagne-latest.osm.pbf
escale-valhalla-dev:
    mkdir -p .dev/valhalla
    docker compose -f deploy/docker-compose.dev.yml --profile escale up -d valhalla

# security : dépendances de dev en Docker (Redis, Keycloak, Mailpit, écho), gateway en local.
# Actions : up, start (build puis lance le gateway), stop, down, reset (supprime les volumes), logs, status
security-dev action:
    scripts/security/dev.sh {{action}}

# Suites de bout en bout de security : demandent `just security-dev up` puis `just security-dev start`
security-bruno:
    scripts/security/bruno.sh

security-ws:
    python3 scripts/security/ws_test.py

security-refresh:
    python3 scripts/security/refresh_test.py

security-regressions:
    python3 scripts/security/security_test.py

# Chaque route du code est couverte par la suite Bruno
security-coverage:
    python3 scripts/security/check_coverage.py

security-test-all: test-security security-coverage (security-dev "up") (security-dev "start") security-bruno security-ws security-refresh security-regressions

# aegis : backend sur 127.0.0.1:8091, demande dev-up (Postgres et Redis)
aegis-dev-run:
    cd api/aegis && set -a && . ../../deploy/dev.env && set +a && cargo run

aegis-image:
    docker build -f api/aegis/Dockerfile -t aegis:local .

# Entracte : backend sur 127.0.0.1:8092, demande dev-up, le gateway et aegis (AEGIS_URL=http://127.0.0.1:8091), ffmpeg
entracte-dev-run:
    set -a && . deploy/dev.env && set +a && AEGIS_URL="${AEGIS_URL:-http://127.0.0.1:8091}" cargo run -p entracte

entracte-image:
    docker build -f api/entracte/Dockerfile -t entracte:local .

# Sablier : backend sur 127.0.0.1:8095, demande dev-up, le gateway et aegis (AEGIS_URL=http://127.0.0.1:8091)
sablier-dev-run:
    set -a && . deploy/dev.env && set +a && AEGIS_URL="${AEGIS_URL:-http://127.0.0.1:8091}" cargo run -p sablier

sablier-image:
    docker build -f api/sablier/Dockerfile -t sablier:local .

# Régie : backend sur 127.0.0.1:8094 ; l'administration passe par taniere-dev-run
regie-dev-run:
    set -a && . deploy/dev.env && set +a && cargo run -p regie

regie-image:
    docker build -f api/regie/Dockerfile -t regie:local .

# Tirelire : backend sur 127.0.0.1:8096, demande dev-up, le gateway et aegis (AEGIS_URL=http://127.0.0.1:8091)
tirelire-dev-run:
    set -a && . deploy/dev.env && set +a && AEGIS_URL="${AEGIS_URL:-http://127.0.0.1:8091}" cargo run -p tirelire

tirelire-image:
    docker build -f api/tirelire/Dockerfile -t tirelire:local .

# Griffon : backend sur 127.0.0.1:8098 (fichiers dans /tmp/griffon-fichiers), demande dev-up, le gateway et aegis (AEGIS_URL=http://127.0.0.1:8091)
griffon-dev-run:
    set -a && . deploy/dev.env && set +a && AEGIS_URL="${AEGIS_URL:-http://127.0.0.1:8091}" cargo run -p griffon

griffon-image:
    docker build -f api/griffon/Dockerfile -t griffon:local .

# Pellicule : backend sur 127.0.0.1:8100 (envois dans /tmp/pellicule-envois), demande dev-up, le gateway, aegis (AEGIS_URL=http://127.0.0.1:8091),
# un S3 local (PELLICULE_S3_* de deploy/dev.env), ffmpeg, exiftool et heif-convert
pellicule-dev-run:
    set -a && . deploy/dev.env && set +a && AEGIS_URL="${AEGIS_URL:-http://127.0.0.1:8091}" cargo run -p pellicule

pellicule-image:
    docker build -f api/pellicule/Dockerfile -t pellicule:local .

# Vigie : backend sur 127.0.0.1:8101, demande dev-up ; l'administration passe par taniere-dev-run ; front : npm run dev --workspace web/vigie
vigie-dev-run:
    set -a && . deploy/dev.env && set +a && cargo run -p vigie

vigie-image:
    docker build -f api/vigie/Dockerfile -t vigie:local .

# Grenier : backend sur 127.0.0.1:8102, demande dev-up ; l'administration passe par taniere-dev-run
grenier-dev-run:
    set -a && . deploy/dev.env && set +a && cargo run -p grenier

grenier-image:
    docker build -f api/grenier/Dockerfile -t grenier:local .

# Sentinelle : backend sur 127.0.0.1:8103, demande dev-up ; l'administration passe par taniere-dev-run
sentinelle-dev-run:
    set -a && . deploy/dev.env && set +a && cargo run -p sentinelle

sentinelle-image:
    docker build -f api/sentinelle/Dockerfile -t sentinelle:local .

# Tanière : backend sur 127.0.0.1:8104, demande dev-up, le gateway et les services qu'elle administre ; front : npm run dev --workspace web/taniere
taniere-dev-run:
    set -a && . deploy/dev.env && set +a && cargo run -p taniere

taniere-image:
    docker build -f api/taniere/Dockerfile -t taniere:local .

# Escale : backend sur 127.0.0.1:8099, demande dev-up, le gateway, aegis (AEGIS_URL=http://127.0.0.1:8091) et, pour calculer, just escale-valhalla-dev
escale-dev-run:
    set -a && . deploy/dev.env && set +a && AEGIS_URL="${AEGIS_URL:-http://127.0.0.1:8091}" cargo run -p escale

escale-image:
    docker build -f api/escale/Dockerfile -t escale:local .
