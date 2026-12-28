#!/bin/sh
# Génère au démarrage la configuration d'exécution (config.js) et la politique de sécurité (CSP) d'après l'environnement,
# complété par /etc/plbls.env (plbls.env de la racine du dépôt, copié au build) pour chaque variable absente ou vide.
#   API_URL           URL publique de l'API Estompe, ex. https://api.plbls.fr/estompe
#   GATEWAY_URL       URL d'auth-gateway, ex. https://api.plbls.fr/security
#   VOICE_URL         URL publique de LiveKit (wss://...), ex. wss://voice.plbls.fr
#   KEYCLOAK_ISSUER   (facultatif) émetteur Keycloak, utile seulement à l'app Windows
#   ENTRACTE_PUBLIC_URL (facultatif) URL publique de l'API d'Entracte, ex. https://api.plbls.fr/entracte ; vide = pas de section Entracte
#   REGIE_PUBLIC_URL (facultatif) URL publique de l'API de Régie, ex. https://api.plbls.fr/regie ; vide = pas de section Régie
#   SABLIER_PUBLIC_URL (facultatif) URL publique de l'API de Sablier, ex. https://api.plbls.fr/sablier ; vide = pas de battement de temps d'utilisation
#   TIRELIRE_PUBLIC_URL (facultatif) URL publique de l'API de Tirelire, ex. https://api.plbls.fr/tirelire ; vide = pas de section Tirelire
#   GRIFFON_PUBLIC_URL (facultatif) URL publique de l'API de Griffon, ex. https://api.plbls.fr/griffon ; vide = pas de section Griffon
#   PELLICULE_PUBLIC_URL (facultatif) URL publique de l'API de Pellicule, ex. https://api.plbls.fr/pellicule ; vide = pas de section Pellicule
#   VIGIE_PUBLIC_URL (facultatif) URL publique de Vigie, ex. https://status.plbls.fr ; vide = pas d'administration des surveillances
#   GRENIER_PUBLIC_URL (facultatif) URL publique de Grenier, ex. https://api.plbls.fr/grenier ; vide = pas de suivi du NAS
#   SENTINELLE_PUBLIC_URL (facultatif) URL publique de Sentinelle, ex. https://api.plbls.fr/sentinelle ; vide = pas de journaux des services
#   ESCALE_PUBLIC_URL (facultatif) URL publique de l'API d'Escale, ex. https://api.plbls.fr/escale ; vide = pas de section Voyages
set -eu

if [ -r /etc/plbls.env ]; then
  for cle in API_URL GATEWAY_URL VOICE_URL KEYCLOAK_ISSUER ENTRACTE_PUBLIC_URL REGIE_PUBLIC_URL SABLIER_PUBLIC_URL TIRELIRE_PUBLIC_URL GRIFFON_PUBLIC_URL PELLICULE_PUBLIC_URL ESCALE_PUBLIC_URL VIGIE_PUBLIC_URL GRENIER_PUBLIC_URL SENTINELLE_PUBLIC_URL; do
    if [ -z "$(printenv "$cle" || true)" ]; then
      valeur=$(sed -n "s/^$cle=//p" /etc/plbls.env | tail -n 1)
      export "$cle=$valeur"
    fi
  done
fi

: "${API_URL:?API_URL est obligatoire}"
GATEWAY_URL="${GATEWAY_URL:-https://api.plbls.fr/security}"
VOICE_URL="${VOICE_URL:-}"
KEYCLOAK_ISSUER="${KEYCLOAK_ISSUER:-}"
ENTRACTE_PUBLIC_URL="${ENTRACTE_PUBLIC_URL:-}"
REGIE_PUBLIC_URL="${REGIE_PUBLIC_URL:-}"
SABLIER_PUBLIC_URL="${SABLIER_PUBLIC_URL:-}"
TIRELIRE_PUBLIC_URL="${TIRELIRE_PUBLIC_URL:-}"
GRIFFON_PUBLIC_URL="${GRIFFON_PUBLIC_URL:-}"
PELLICULE_PUBLIC_URL="${PELLICULE_PUBLIC_URL:-}"
ESCALE_PUBLIC_URL="${ESCALE_PUBLIC_URL:-}"
VIGIE_PUBLIC_URL="${VIGIE_PUBLIC_URL:-}"
GRENIER_PUBLIC_URL="${GRENIER_PUBLIC_URL:-}"
SENTINELLE_PUBLIC_URL="${SENTINELLE_PUBLIC_URL:-}"

# Les valeurs finissent dans du JavaScript et dans un en-tête HTTP : on refuse tout caractère inattendu.
for v in "$API_URL" "$GATEWAY_URL" "$VOICE_URL" "$KEYCLOAK_ISSUER" "$ENTRACTE_PUBLIC_URL" "$REGIE_PUBLIC_URL" "$SABLIER_PUBLIC_URL" "$TIRELIRE_PUBLIC_URL" "$GRIFFON_PUBLIC_URL" "$PELLICULE_PUBLIC_URL" "$ESCALE_PUBLIC_URL" "$VIGIE_PUBLIC_URL" "$GRENIER_PUBLIC_URL" "$SENTINELLE_PUBLIC_URL"; do
  case "$v" in
    *[!A-Za-z0-9:/._-]*) echo "valeur de configuration invalide : $v" >&2; exit 1 ;;
  esac
done

cat > /usr/share/nginx/html/config.js <<JS
globalThis.__ESTOMPE__ = { apiUrl: "$API_URL", gatewayUrl: "$GATEWAY_URL", keycloakIssuer: "$KEYCLOAK_ISSUER", entracteUrl: "$ENTRACTE_PUBLIC_URL", regieUrl: "$REGIE_PUBLIC_URL", sablierUrl: "$SABLIER_PUBLIC_URL", tirelireUrl: "$TIRELIRE_PUBLIC_URL", griffonUrl: "$GRIFFON_PUBLIC_URL", pelliculeUrl: "$PELLICULE_PUBLIC_URL", escaleUrl: "$ESCALE_PUBLIC_URL", vigieUrl: "$VIGIE_PUBLIC_URL", grenierUrl: "$GRENIER_PUBLIC_URL", sentinelleUrl: "$SENTINELLE_PUBLIC_URL" }
JS

# Une source CSP avec un chemin sans / final ne vaut que ce chemin exact : la CSP ne garde que l'origine de chaque URL.
origine() { printf '%s' "$1" | sed -E 's#^([a-z]+://[^/]+).*#\1#'; }
API_URL=$(origine "$API_URL")
GATEWAY_URL=$(origine "$GATEWAY_URL")
VOICE_URL=$(origine "$VOICE_URL")
ENTRACTE_PUBLIC_URL=$(origine "$ENTRACTE_PUBLIC_URL")
REGIE_PUBLIC_URL=$(origine "$REGIE_PUBLIC_URL")
SABLIER_PUBLIC_URL=$(origine "$SABLIER_PUBLIC_URL")
TIRELIRE_PUBLIC_URL=$(origine "$TIRELIRE_PUBLIC_URL")
GRIFFON_PUBLIC_URL=$(origine "$GRIFFON_PUBLIC_URL")
PELLICULE_PUBLIC_URL=$(origine "$PELLICULE_PUBLIC_URL")
ESCALE_PUBLIC_URL=$(origine "$ESCALE_PUBLIC_URL")
VIGIE_PUBLIC_URL=$(origine "$VIGIE_PUBLIC_URL")
GRENIER_PUBLIC_URL=$(origine "$GRENIER_PUBLIC_URL")
SENTINELLE_PUBLIC_URL=$(origine "$SENTINELLE_PUBLIC_URL")
API_WS=$(printf '%s' "$API_URL" | sed 's#^http#ws#')
# LiveKit : signalisation en wss, repli de validation en https
VOICE_HTTP=$(printf '%s' "$VOICE_URL" | sed 's#^ws#http#')
CSP="default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: $API_URL $ENTRACTE_PUBLIC_URL $PELLICULE_PUBLIC_URL https://*.giphy.com https://img.youtube.com https://data.geopf.fr; font-src 'self'; media-src 'self' blob: $API_URL $ENTRACTE_PUBLIC_URL $PELLICULE_PUBLIC_URL; connect-src 'self' $API_URL $API_WS $VOICE_URL $VOICE_HTTP $ENTRACTE_PUBLIC_URL $REGIE_PUBLIC_URL $SABLIER_PUBLIC_URL $TIRELIRE_PUBLIC_URL $GRIFFON_PUBLIC_URL $PELLICULE_PUBLIC_URL $ESCALE_PUBLIC_URL $VIGIE_PUBLIC_URL $GRENIER_PUBLIC_URL $SENTINELLE_PUBLIC_URL $GATEWAY_URL https://data.geopf.fr; worker-src 'self'; manifest-src 'self'; object-src 'none'; frame-src 'self' https://www.youtube-nocookie.com https://player.twitch.tv https://clips.twitch.tv https://player.vimeo.com https://www.dailymotion.com; base-uri 'none'; frame-ancestors 'none'; form-action 'self' $GATEWAY_URL"

cat > /etc/nginx/estompe-headers.inc <<HDR
add_header Content-Security-Policy "$CSP" always;
add_header X-Content-Type-Options "nosniff" always;
add_header X-Frame-Options "DENY" always;
add_header Referrer-Policy "strict-origin-when-cross-origin" always;
add_header Permissions-Policy "camera=(self), display-capture=(self), geolocation=(), microphone=(self)" always;
HDR

# Atelier (/atelier/) : jamais de requête vers les services, scripts en ligne limités aux importmap du build (empreintes.csp), cadre permis à l'app web et aux apps natives.
EMPREINTES=$(cat /usr/share/nginx/html/atelier/empreintes.csp 2>/dev/null || true)
CSP_ATELIER="default-src 'self'; script-src 'self' 'wasm-unsafe-eval' $EMPREINTES; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; media-src 'self' data: blob:; connect-src 'self' data: blob:; worker-src 'self' blob:; frame-src 'self' data: blob:; object-src 'none'; base-uri 'self'; form-action 'none'; frame-ancestors 'self' https://tauri.localhost http://tauri.localhost tauri://localhost"

cat > /etc/nginx/estompe-atelier-headers.inc <<HDR
add_header Content-Security-Policy "$CSP_ATELIER" always;
add_header X-Content-Type-Options "nosniff" always;
add_header Referrer-Policy "strict-origin-when-cross-origin" always;
add_header Permissions-Policy "camera=(), display-capture=(), geolocation=(), microphone=()" always;
HDR
