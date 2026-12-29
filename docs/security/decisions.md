# Décisions

- Nom de domaine du gateway : `api.plbls.fr/security`.
- Hébergement : Docker Compose.
- Rôles par client (`resource_access`) en plus des rôles realm : oui.
- Pas de route vers le monolithe dans le gateway : un front qui l'appelle encore le fait en direct.
- WebSocket : le proxy relaie l'upgrade (authentification et contrôle d'`Origin` avant l'upgrade).
- Issuer Keycloak : jamais en dur, fourni par `KEYCLOAK_ISSUER` (`plbls.env` en prod ; `GATEWAY__OIDC__ISSUER` l'emporte, pour le Keycloak local en dev). C'est l'URL publique (`iss` des tokens, redirections du navigateur). Les appels du gateway vers Keycloak (discovery, token, JWKS, révocation) passent par `GATEWAY__OIDC__INTERNAL_ISSUER` (réseau Docker) pour ne pas traverser Cloudflare.
