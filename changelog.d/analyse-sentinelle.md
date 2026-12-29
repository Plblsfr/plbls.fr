- [x] Analyse quotidienne de Sentinelle plus claire quand elle échoue. Elle nomme les secrets GitHub absents, dit si un refus vient de Sentinelle ou de Cloudflare, et ne vérifie plus le certificat de Tanière, joignable par Tailscale seulement. Non vérifié : lancement réel dans GitHub.

## Note
Rien

## Déploiement
- Avant : ajouter le secret `SENTINELLE_PACKAGES_TOKEN` dans l’environnement GitHub `packages`
