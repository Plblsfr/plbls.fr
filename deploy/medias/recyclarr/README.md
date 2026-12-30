# Recyclarr

Crée le profil `Compact 1080p MULTi` dans Radarr et Sonarr, d'après les [TRaSH Guides](https://trash-guides.info). Il ne télécharge rien, ne supprime aucun fichier et n'assigne le profil à rien : le choisir dans Radarr ou Sonarr.

Réglages : [`recyclarr.yml`](recyclarr.yml), copiés dans l'image. Les modifier demande une livraison.

## Ordre de préférence

| Score | Réglage | Effet |
|---|---|---|
| +5000 | `Language: Original + French` | MULTi (VO et VF) passe toujours devant une VF seule |
| +2000 | `x265` | à langue égale, x265 passe devant les meilleurs groupes x264 (+1800) |
| -10000 | `Language: Not French` (score des guides), 2160p, remux | rejeté |

- `[Optional] Golden Rule HD`, qui rejette le x265 en 1080p, est désactivé (`skip`).
- Tailles en Mo par minute : 50 au plus en 1080p, soit environ 6 Go pour 2 h. Elles valent pour **tous** les profils de Radarr et Sonarr, pas seulement celui-ci.
- Un film existant passé sur ce profil peut être téléchargé de nouveau et remplacé s'il reste surveillé.

## Essayer, dans le conteneur

```sh
recyclarr sync --preview
recyclarr list custom-formats radarr
```
