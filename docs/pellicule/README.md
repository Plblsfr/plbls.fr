# Pellicule

Photos et vidéos. Le téléphone Android sauvegarde, Windows et le web importent à la main. Les originaux restent intacts. Logo : [`logo/`](logo).

```mermaid
flowchart LR
  A[App] -->|1. empreinte SHA-256| P[pellicule-api]
  A -->|2. morceaux de 16 Mio, reprise possible| P
  P -->|3. date, lieu, miniature, aperçu, copie vidéo| T[Traitement]
  T -->|4. chiffré| S[(Stockage S3)]
  P --> B[(PostgreSQL)]
  W[Apps Windows et Android] -->|étiquettes et visages, calculés sur l'appareil| P
```

| Où | Quoi |
|---|---|
| [`api/pellicule`](../../api/pellicule/README.md) | API Rust, base `pellicule` |
| [`openapi.yaml`](openapi.yaml) | routes, vérifiées par un test |
| `web/estompe/src/sections/pellicule` | interface et éditeur |
| `apps/estompe/crates/core`, module `vision` | analyse sur l'appareil |

Une seule permission, `pellicule:access`, fermée par défaut.

## Stockage

- **`PELLICULE_CHIFFREMENT_CLE` perdue = photos perdues.** En garder une copie hors de Vault.
- Chaque objet est chiffré par blocs de 1 Mio (AES-256-GCM) : on peut lire un passage de vidéo sans tout télécharger, et un objet tronqué ou déplacé ne s'ouvre pas.
- Dates, lieux et noms de fichiers sont en clair dans PostgreSQL.
- Aucune adresse présignée : l'API sert chaque fichier.
- Stockage injoignable : le média est réessayé, jusqu'à toutes les 6 heures. Un format illisible reste sauvegardé, sans miniature.
- Une retouche garde ses réglages et son rendu à côté de l'original, qu'on peut toujours retrouver.

## Suppressions

```mermaid
flowchart LR
  T[Supprimée sur le téléphone] --> Q{Envoyée par cet appareil ?}
  Q -->|non| X[Ignorée]
  Q -->|oui| N{Plus de 50 d'un coup ?}
  N -->|oui| C[Confirmation demandée]
  C --> B[Corbeille]
  N -->|non| B
  B -->|PELLICULE_CORBEILLE_JOURS| E[Effacée]
  S[Supprimée sur le serveur] -->|GET /sync| R[Retirée du téléphone]
```

Restaurer une photo ne la remet pas sur le téléphone. Supprimer un album ne supprime pas ses photos.

## Vie privée

- **Aucune photo ni position ne part vers un tiers.** La commune est cherchée dans `villes.tsv`, gardé dans le service (source GeoNames, CC BY 4.0), à refaire par `node scripts/pellicule/villes.mjs`.
- Étiquettes et visages sont calculés par les apps Windows et Android, avec des modèles d'environ 390 Mo téléchargés une fois. Le serveur ne fait que regrouper les visages. Le web affiche seulement.
- Un album se partage avec un compte, en lecture ou en ajout. Chacun ne modifie que ses photos.

## Vidéo dans les apps

Le lecteur ne peut pas envoyer de jeton : `POST /media/{id}/stream` donne un billet signé, valable six heures pour cette vidéo.

## Mise en service

Secrets et stockage : [`deploy/pellicule/.env.example`](../../deploy/pellicule/.env.example). Variables : [`variables.toml`](../../variables.toml).
