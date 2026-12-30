# Sablier

Statistiques, trophées et récaps de plbls.fr. Logo : [`logo/sablier.svg`](logo/sablier.svg).

```mermaid
flowchart LR
  E[Entracte] --> F[[File Redis]]
  M[Estompe] --> F
  V[Virage] --> X[Escale] --> F
  APP[App ouverte] -->|battement| S
  F --> S[Sablier]
  S --> B[(Évènements bruts, 13 mois)]
  S --> A[(Agrégats par jour, gardés)]
  A --> T[Trophées, séries, récaps]
  A --> P[Stats de la personne]
  S <-->|profil visible ?| M
```

| Où | Quoi |
|---|---|
| [`api/sablier`](../../api/sablier/README.md) | API Rust, base `sablier` |
| [`evenements.rs`](../../api/commun/src/evenements.rs), `emission.rs` | format et envoi des évènements, partagés |
| [`openapi.yaml`](openapi.yaml) | routes et réponses, vérifiées par un test |
| `web/apps/stats` | section « Stats » |

## Qui voit quoi

| Qui | Voit | Condition |
|---|---|---|
| La personne | toutes ses stats, son export, qui les a consultées | `sablier:access`, plus `entracte:access` ou `virage:access` pour ces domaines |
| Une autre personne | seulement ce qui est partagé | profil visible dans Estompe, et accès au domaine |
| Un administrateur | tout | chaque consultation est écrite au journal, regroupée sur 10 minutes |

- Tout est privé par défaut. Un trophée caché n'apparaît nulle part avant d'être débloqué.
- Seules les routes `/admin/people/{sub}` et `/profiles/{user}` visent quelqu'un d'autre. Un test le vérifie.
- Estompe injoignable : le profil public répond vide, jamais avec des données.
- Aucun évènement ne contient de texte, de nom de fichier, de lieu ni l'identité d'une autre personne. Une conversation privée est comptée sous `prive`, sans identifiant.

## Évènements

```mermaid
sequenceDiagram
  participant S as Service
  participant R as Redis
  participant B as Sablier
  S->>R: évènement (perdu si Redis est en panne, jamais bloquant)
  R->>B: lecture par le groupe « sablier »
  B->>B: évènement brut et agrégats, en une transaction
  B->>R: accusé de réception
```

- L'`id` est stable pour un même fait : un évènement déjà reçu, en direct ou par import, est ignoré.
- Un évènement inconnu est écarté : **déployer Sablier avant le service qui l'émet**.
- Une seule instance de Sablier lit la file. Une écriture en échec est reprise.
- Un import plus long que `SABLIER_FILE_MAX` doit se faire pendant que Sablier lit, sinon le début est perdu sans erreur.
- Les noms des statistiques sont figés : trophées et récaps s'appuient dessus. Liste dans `domaines/` et `catalogue.rs`.

## Comment on compte

| Notion | Règle |
|---|---|
| Jour | fuseau `FUSEAU`, changements d'heure compris |
| Temps d'utilisation | temps depuis le battement précédent, plafonné à un intervalle. Deux appareils ouverts ne comptent pas double |
| Session Entracte | lectures espacées de 30 minutes au plus, comptée au jour de son début |
| Import | compte pour les totaux, jamais pour les sessions, enchaînements, abandons et intros passées |
| Vocal | seulement à deux personnes ou plus |
| Série de jours | au moins une action réelle. Le temps d'utilisation seul ne suffit pas |
| Virage | conduites acceptées par la personne, comptées au jour de leur fin |

## Trophées

- **À paliers** : une stat, une période et 1 à 6 seuils. **Exploit** : une condition écrite dans `exploits.rs`.
- Un palier débloqué le reste, même si le seuil monte. Sa date est le jour où le seuil a été atteint.
- Créer ou modifier un trophée recalcule tout l'historique. On le désactive, on ne le supprime pas.
- L'évaluation tourne toutes les 10 secondes, à part de la lecture de la file.

## Récaps

Le récap d'un mois est créé le mois d'après. Celui de l'année l'est dès `SABLIER_RECAP_ANNEE_DES` (31 décembre à 7 h), avec l'activité connue à cette heure : la fin de la journée n'y est pas. Il faut au moins `SABLIER_RECAP_JOURS_MIN` jours d'activité (`SABLIER_RECAP_JOURS_MIN_ANNEE` pour l'année). Le contenu est figé. Si aegis ne répond pas, la création attend, pour ne pas figer un récap incomplet.

Le récap d'un mois de décembre s'affiche dans un décor de Noël animé : `themeRecap` (`web/apps/stats/recap.ts`) choisit le thème, `RecapNoel.svelte` le dessine. Une fenêtre de l'immeuble est allumée par jour actif.

Le récap de l'année est un feu d'artifice du Nouvel An, calculé en WebGL2 sans dépendance :

| Fichier (`web/apps/stats/`) | Rôle |
|---|---|
| `recap.ts` | les écrans, le chiffre à écrire (`figureDe`) et la place parmi les autres (`place`) |
| `lieux.ts` | un lieu dessiné par écran, avec son ciel et son eau |
| `feu.ts` | les étincelles, la ville reflétée dans l'eau, le trajet d'un lieu à l'autre |
| `RecapFeu.svelte` | relie les deux au récap. Sans WebGL2, le récap s'affiche en texte sur un fond de nuit |

La place parmi les autres est figée avec le récap, sans nom. Il faut `SABLIER_RECAP_COMPARAISON_MIN` personnes sur une stat pour qu'elle existe. L'interface ne montre jamais un mauvais rang.

## Export et effacement

- Toute table avec une colonne `sub` entre dans `tables_personnelles()` et dans l'export. Deux tests le vérifient.
- Effacer supprime tout, sauf le journal des consultations. La collecte repart de zéro.
- **Ne pas relancer un import après un effacement** : il rendrait ses anciennes statistiques à la personne.

## Mise en service

1. Créer la base `sablier`.
2. Vault : `AEGIS_TOKEN_SABLIER` et `SABLIER_ESTOMPE_TOKEN` dans `secret/sablier`, `SABLIER_REDIS_PASSWORD` dans `secret/commun`, sans `$`.
3. Donner `sablier:access` dans Administration › accès.
4. Une seule fois, pour l'historique : `entracte importer-sablier` et [`estompe-api importer-sablier`](../estompe/sablier.md).

L'utilisateur Redis `sablier` est créé par le compose. Variables : [`variables.toml`](../../variables.toml).
