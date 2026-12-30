# Cloudflare : « Reconnexion en cours » sur certains PC

- **Symptôme** : La connexion en direct échoue en quelques millisecondes (code 1006) sur certains réseaux. Présence et vocal absents.
- **Cause** : HTTP/3 (QUIC) était activé dans Cloudflare.
- **À faire** : Garder HTTP/3 désactivé sur la zone. Avant de chercher dans le code : `docker logs <estompe-api> 2>&1 | grep 'ws:'`.
