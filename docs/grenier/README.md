# Grenier

Suivi du NAS, une Raspberry Pi 4. Logo : [`logo/`](logo).

```mermaid
flowchart LR
  N[NAS] -->|une mesure par minute, GRENIER_NAS_TOKEN| G[grenier-api]
  G -->|30 jours| B[(PostgreSQL)]
  G --> T[Tanière, Machines › NAS]
```

Code : [`api/grenier`](../../api/grenier/README.md). Routes : [`openapi.yaml`](openapi.yaml). Interface : `web/taniere/src/sections/grenier`. Le script du NAS n'est pas dans ce dépôt.

| | Orange | Rouge |
|---|---|---|
| Raspberry Pi | 70 °C, ou bridée | |
| Disque | 45 °C, secteurs réalloués ou en attente | 50 °C, ou refusé par SMART |
| Volume | plein à plus de 85 % | erreur btrfs |
| Onduleur | état inhabituel sur secteur | plus sur secteur |
| Mesures | valeur illisible | aucune depuis 5 minutes |

- Une mesure est datée à sa réception : l'horloge du NAS peut être fausse après un démarrage.
- Grenier n'envoie aucune alerte : le NAS envoie ses propres e-mails.

## Mise en service

1. Base `grenier` sur le PostgreSQL partagé (les tables sont créées au démarrage).
2. `GRENIER_NAS_TOKEN` (`secret/grenier`) et `TANIERE_TOKEN` (`secret/commun`) dans Vault et dans les variables de la stack.
3. Route `api.plbls.fr/grenier` vers `grenier-api` port 8080, chemin retiré avant de transmettre.
4. La valeur de `GRENIER_NAS_TOKEN` dans le script du NAS.
