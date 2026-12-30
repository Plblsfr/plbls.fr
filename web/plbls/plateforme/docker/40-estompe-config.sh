#!/bin/sh
# Génère au démarrage la configuration d'exécution (config.js) et la politique de sécurité (CSP) d'après l'environnement,
# complété par /etc/plbls.env (plbls.env de la racine du dépôt, copié au build) pour chaque variable absente ou vide.
#   API_URL           URL publique de l'API Estompe, ex. https://api.plbls.fr/estompe
#   GATEWAY_URL       URL d'auth-gateway, ex. https://api.plbls.fr/security
#   VOICE_URL         URL publique de LiveKit (wss://...), ex. wss://voice.plbls.fr
#   KEYCLOAK_ISSUER   (facultatif) émetteur Keycloak, utile seulement à l'app Windows
#   ENTRACTE_PUBLIC_URL (facultatif) URL publique de l'API d'Entracte, ex. https://api.plbls.fr/entracte ; vide = pas de section Entracte
#   SABLIER_PUBLIC_URL (facultatif) URL publique de l'API de Sablier, ex. https://api.plbls.fr/sablier ; vide = pas de battement de temps d'utilisation
#   TIRELIRE_PUBLIC_URL (facultatif) URL publique de l'API de Tirelire, ex. https://api.plbls.fr/tirelire ; vide = pas de section Tirelire
#   PELLICULE_PUBLIC_URL (facultatif) URL publique de l'API de Pellicule, ex. https://api.plbls.fr/pellicule ; vide = pas de section Pellicule
#   TANIERE_URL       (facultatif) adresse de Tanière, l'administration, ex. https://taniere.plbls.fr ; vide = pas de lien
#   TANIERE_PUBLIC_URL (facultatif) sa porte publique, ex. https://api.plbls.fr/taniere ; vide = pas de signalements
#   ESCALE_PUBLIC_URL (facultatif) URL publique de l'API d'Escale, ex. https://api.plbls.fr/escale ; vide = pas de section Voyages
#   GATEWAY__PASSKEYS__ANDROID_CERT (facultatif) empreinte du certificat de l'APK, écrite dans .well-known/assetlinks.json
#   GATEWAY__PASSKEYS__TANIERE_CERT (facultatif) la même empreinte pour l'APK de Tanière
#   GEOPF_URL         adresse de la Géoplateforme de l'IGN (fonds de carte et géocodage)
#   FUSEAU            fuseau horaire des voyages
#   TANIERE_CAPTURES_MAX images au plus par signalement
set -eu

if [ -r /etc/plbls.env ]; then
  for cle in API_URL GATEWAY_URL VOICE_URL KEYCLOAK_ISSUER ENTRACTE_PUBLIC_URL SABLIER_PUBLIC_URL TIRELIRE_PUBLIC_URL PELLICULE_PUBLIC_URL ESCALE_PUBLIC_URL TANIERE_URL TANIERE_PUBLIC_URL PELLICULE_APP_CHEMIN GEOPF_URL FUSEAU TANIERE_CAPTURES_MAX GATEWAY__PASSKEYS__ANDROID_CERT GATEWAY__PASSKEYS__TANIERE_CERT; do
    if [ -z "$(printenv "$cle" || true)" ]; then
      valeur=$(sed -n "s/^$cle=//p" /etc/plbls.env | tail -n 1)
      export "$cle=$valeur"
    fi
  done
fi

: "${API_URL:?API_URL est obligatoire}"
: "${GEOPF_URL:?GEOPF_URL est obligatoire}"
: "${FUSEAU:?FUSEAU est obligatoire}"
: "${TANIERE_CAPTURES_MAX:?TANIERE_CAPTURES_MAX est obligatoire}"
: "${GATEWAY_URL:?GATEWAY_URL est obligatoire}"
ANDROID_CERT="${GATEWAY__PASSKEYS__ANDROID_CERT:-}"
TANIERE_CERT="${GATEWAY__PASSKEYS__TANIERE_CERT:-}"
VOICE_URL="${VOICE_URL:-}"
KEYCLOAK_ISSUER="${KEYCLOAK_ISSUER:-}"
ENTRACTE_PUBLIC_URL="${ENTRACTE_PUBLIC_URL:-}"
SABLIER_PUBLIC_URL="${SABLIER_PUBLIC_URL:-}"
TIRELIRE_PUBLIC_URL="${TIRELIRE_PUBLIC_URL:-}"
PELLICULE_PUBLIC_URL="${PELLICULE_PUBLIC_URL:-}"
ESCALE_PUBLIC_URL="${ESCALE_PUBLIC_URL:-}"
TANIERE_URL="${TANIERE_URL:-}"
TANIERE_PUBLIC_URL="${TANIERE_PUBLIC_URL:-}"
PELLICULE_APP_CHEMIN="${PELLICULE_APP_CHEMIN:-}"

# Les valeurs finissent dans du JavaScript et dans un en-tête HTTP : on refuse tout caractère inattendu.
for v in "$API_URL" "$GATEWAY_URL" "$VOICE_URL" "$KEYCLOAK_ISSUER" "$ENTRACTE_PUBLIC_URL" "$SABLIER_PUBLIC_URL" "$TIRELIRE_PUBLIC_URL" "$PELLICULE_PUBLIC_URL" "$ESCALE_PUBLIC_URL" "$TANIERE_URL" "$TANIERE_PUBLIC_URL" "$GEOPF_URL" "$FUSEAU" "$ANDROID_CERT" "$TANIERE_CERT"; do
  case "$v" in
    *[!A-Za-z0-9:/._-]*) echo "valeur de configuration invalide : $v" >&2; exit 1 ;;
  esac
done

case "$PELLICULE_APP_CHEMIN" in
  '') : > /etc/nginx/pellicule-app.inc ;;
  *[!A-Za-z0-9/_-]*|*//*|*/|[!/]*) echo "PELLICULE_APP_CHEMIN invalide : $PELLICULE_APP_CHEMIN" >&2; exit 1 ;;
  *)
    cat > /etc/nginx/pellicule-app.inc <<INC
location = $PELLICULE_APP_CHEMIN {
    absolute_redirect off;
    return 301 $PELLICULE_APP_CHEMIN/;
}
location ^~ $PELLICULE_APP_CHEMIN/ {
    rewrite ^$PELLICULE_APP_CHEMIN(/(config\.js|(mediapipe|voyages)/.*))\$ \$1 last;
    rewrite ^$PELLICULE_APP_CHEMIN/(.*)\$ /solo/pellicule/\$1 last;
}
INC
    ;;
esac

case "$TANIERE_CAPTURES_MAX" in
  *[!0-9]*) echo "TANIERE_CAPTURES_MAX invalide : $TANIERE_CAPTURES_MAX" >&2; exit 1 ;;
esac

cat > /usr/share/nginx/html/config.js <<JS
globalThis.__ESTOMPE__ = { apiUrl: "$API_URL", gatewayUrl: "$GATEWAY_URL", keycloakIssuer: "$KEYCLOAK_ISSUER", entracteUrl: "$ENTRACTE_PUBLIC_URL", sablierUrl: "$SABLIER_PUBLIC_URL", tirelireUrl: "$TIRELIRE_PUBLIC_URL", pelliculeUrl: "$PELLICULE_PUBLIC_URL", escaleUrl: "$ESCALE_PUBLIC_URL", taniereUrl: "$TANIERE_URL", taniereApiUrl: "$TANIERE_PUBLIC_URL", geopfUrl: "$GEOPF_URL", fuseau: "$FUSEAU", capturesMax: $TANIERE_CAPTURES_MAX }
JS

cat > /usr/share/nginx/html/.well-known/assetlinks.json <<JSON
[{ "relation": ["delegate_permission/common.get_login_creds"], "target": { "namespace": "android_app", "package_name": "fr.plbls.estompe", "sha256_cert_fingerprints": ["$ANDROID_CERT"] } },
 { "relation": ["delegate_permission/common.get_login_creds"], "target": { "namespace": "android_app", "package_name": "fr.plbls.taniere", "sha256_cert_fingerprints": ["$TANIERE_CERT"] } }]
JSON

# Une source CSP avec un chemin sans / final ne vaut que ce chemin exact : la CSP ne garde que l'origine de chaque URL.
origine() { printf '%s' "$1" | sed -E 's#^([a-z]+://[^/]+).*#\1#'; }
API_URL=$(origine "$API_URL")
GATEWAY_URL=$(origine "$GATEWAY_URL")
VOICE_URL=$(origine "$VOICE_URL")
ENTRACTE_PUBLIC_URL=$(origine "$ENTRACTE_PUBLIC_URL")
SABLIER_PUBLIC_URL=$(origine "$SABLIER_PUBLIC_URL")
TIRELIRE_PUBLIC_URL=$(origine "$TIRELIRE_PUBLIC_URL")
PELLICULE_PUBLIC_URL=$(origine "$PELLICULE_PUBLIC_URL")
ESCALE_PUBLIC_URL=$(origine "$ESCALE_PUBLIC_URL")
TANIERE_PUBLIC_URL=$(origine "$TANIERE_PUBLIC_URL")
GEOPF_URL=$(origine "$GEOPF_URL")
API_WS=$(printf '%s' "$API_URL" | sed 's#^http#ws#')
# LiveKit : signalisation en wss, repli de validation en https
VOICE_HTTP=$(printf '%s' "$VOICE_URL" | sed 's#^ws#http#')
CSP="default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: $API_URL $ENTRACTE_PUBLIC_URL $PELLICULE_PUBLIC_URL https://*.giphy.com https://img.youtube.com $GEOPF_URL; font-src 'self'; media-src 'self' blob: $API_URL $ENTRACTE_PUBLIC_URL $PELLICULE_PUBLIC_URL; connect-src 'self' $API_URL $API_WS $VOICE_URL $VOICE_HTTP $ENTRACTE_PUBLIC_URL $SABLIER_PUBLIC_URL $TIRELIRE_PUBLIC_URL $PELLICULE_PUBLIC_URL $ESCALE_PUBLIC_URL $TANIERE_PUBLIC_URL $GATEWAY_URL $GEOPF_URL; worker-src 'self'; manifest-src 'self'; object-src 'none'; frame-src 'self' https://www.youtube-nocookie.com https://player.twitch.tv https://clips.twitch.tv https://player.vimeo.com https://www.dailymotion.com; base-uri 'none'; frame-ancestors 'none'; form-action 'self' $GATEWAY_URL"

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
