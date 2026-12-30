# Statistiques envoyées par Estompe

Estompe envoie ses évènements à [Sablier](../sablier/README.md). L'envoi ne bloque jamais une requête.

| Évènement | Quand |
|---|---|
| `estompe.message`, `estompe.fichier` | message envoyé, avec ou sans pièces jointes |
| `estompe.reaction` | une fois pour qui réagit, une fois pour l'auteur du message |
| `estompe.vocal.temps`, `estompe.vocal.appel` | temps à plusieurs, puis total au départ |
| `estompe.partage_ecran` | durée du partage |
| `estompe.cinema.temps`, `estompe.cinema.seance` | salon cinéma à plusieurs, à la place du vocal |

Code : [`core/src/sablier.rs`](../../api/estompe/core/src/sablier.rs) et [`vocal/src/temps.rs`](../../api/estompe/blocks/vocal/src/temps.rs).

```mermaid
flowchart LR
  L[LiveKit] -->|arrivée, départ, partage| V[(voice_sessions)]
  V -->|à chaque changement et toutes les 60 s| C[Compteur en mémoire] --> S[Sablier]
```

- Le compteur est en mémoire : **une seule instance d'`estompe-api`**, sinon tout compte double. Un redémarrage perd moins de 60 secondes.
- Une présence compte 12 heures au plus, au cas où LiveKit ne signale pas un départ.
- Ne comptent pas : sondages, messages du compte système, réactions à son propre message, réactions retirées.
- Un salon privé n'envoie jamais son identifiant. Une réaction porte une empreinte, pas l'identité de qui réagit.

## Importer l'historique

```sh
docker exec <conteneur estompe-api> /estompe-api importer-sablier
```

La commande se relance sans doublon. Elle n'importe ni le vocal, ni les messages déjà supprimés.

## Profil visible

Sablier demande `GET /internal/profile-visible` avec `SABLIER_ESTOMPE_TOKEN`. La réponse est oui pour soi-même, pour un serveur en commun ou une conversation privée existante. Le `sub` n'est rendu que si le profil est visible.
