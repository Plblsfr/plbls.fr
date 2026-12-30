# Escale

Préparer un voyage en voiture en France : étapes, nuits, péage, carburant, partage. Sert aussi les trajets de [Virage](../virage/README.md).

```mermaid
flowchart LR
  EST[Section Voyages] --> E[escale-api]
  VIR[Virage] --> E
  E --> VA[Valhalla : itinéraires]
  E --> PH[Photon : magasins]
  E --> DB[(Base escale)]
  OD[Données publiques] -->|imports| DB
  E -->|trafic, météo, à la demande| OD
  EST -->|fond de carte, adresses| IGN[Géoplateforme IGN]
  E <-->|qui voit ce message ?| ES[Estompe]
  E -->|conduites| SA[Sablier]
```

| Où | Quoi |
|---|---|
| [`api/escale`](../../api/escale/README.md) | API Rust, base `escale` |
| [`openapi.yaml`](openapi.yaml) | routes et réponses, vérifiées par un test |
| `web/estompe/src/sections/escale` | interface |

## Droits

| Permission | Ouvre |
|---|---|
| `escale:access` | ses voyages, ses véhicules, le calcul, les voyages partagés avec soi |
| `virage:access` | les routes de Virage |

L'une n'ouvre pas l'autre. Un voyage est personnel : ni co-édition, ni lien public.

## Calcul d'un voyage

```mermaid
flowchart TD
  A[Étapes : départ, arrêts, nuits, destination] --> B[Découpage en jours]
  B --> C[Itinéraire de chaque jour, Valhalla]
  C --> D{Nuit à règles ?}
  D -->|oui| N[Coupe à la première limite atteinte]
  D -->|non| P
  N --> P[Pauses, péage, carburant, pleins]
  P --> S[Même jour sans péage, pour comparer]
```

- 60 étapes et 30 nuits au plus, jamais deux nuits de suite. Un brouillon peut être incomplet, pas un calcul.
- Une nuit est fixée par un lieu, ou suit des règles : heure limite, conduite maximale, distance maximale, point sur la carte.
- Le jour suivant part à l'heure de reprise, jamais avant l'arrivée. Une arrivée avant 4 h compte pour la veille.
- Modifier le voyage marque le calcul comme périmé. Un calcul peut durer plusieurs minutes et ne se relance jamais tout seul.
- « Éviter les péages » est sûr. « Éviter les autoroutes ou les ferries » est une préférence.

| Coût | Du plus sûr au moins sûr |
|---|---|
| Péage | saisi à la main, tarif gare à gare, estimation au kilomètre (`ESCALE_PEAGE_CENTS_KM`) |
| Carburant | prix saisi, stations à moins de 3 km du trajet, moyenne nationale. Prix de moins de 7 jours |

Montants en centimes, prix au litre en millièmes d'euro, distances en mètres, durées en secondes.

## Partage

Le lien est un message ordinaire. Escale demande à Estompe si le lecteur voit ce message et si son auteur possède le voyage. Sinon, 404. Le destinataire voit toujours l'état du moment.

## Trajets de Virage

`POST /trajets` rend le plus rapide, et le même sans péage. Rien n'est enregistré ni écrit dans les journaux.

- **Retard** : cherché sur les 200 premiers kilomètres. `verifie_m` dit quelle longueur des capteurs couvrent : ailleurs, un retard nul ne veut pas dire « pas de bouchon ».
- **Détour** : proposé s'il fait gagner au moins 2 minutes.
- **Limitation** inconnue : `null`, jamais devinée.
- **Recalcul** : un seul trajet, sans péage chiffré, pour répondre vite.

### Alertes routières

`GET /alertes` rend les alertes d'une zone et l'état de chaque source. Une source en panne ne bloque pas les autres.

```mermaid
flowchart LR
  F[Fichier officiel des radars] --> R[Rattaché à une route]
  R --> Z[Zone de 300 m, 2 km ou 4 km]
  Z --> D{Sens confirmé ?}
  D -->|oui| U[Alerte dans ce sens]
  D -->|non| T[Alerte dans les deux sens]
```

- **La loi interdit de donner la place d'un radar.** On n'enregistre, ne renvoie et n'écrit dans les journaux ni position, ni numéro, ni type. La zone est décalée par un secret, stable d'un import à l'autre.
- Le sens vient de la carte officielle, sinon de `sens_radars.csv`. Les tourelles valent toujours pour les deux sens.
- Une liste de radars qui perd plus d'un quart des zones est refusée, l'ancienne reste.
- **Incidents** : Bison Futé. Tout ce qui touche à un contrôle routier est ignoré. Une fermeture dont les horaires ne sont pas compris est ignorée.
- **Trafic** : lu à la demande, gardé 2 minutes. Un capteur qui ne compte aucun véhicule est ignoré, car un capteur mort reste « congestionné ». Pas de données en Île-de-France, à Lille, Metz et Nancy, ni sur les autoroutes à péage.

### Recherche de magasins

`GET /recherche` interroge Photon, hébergé avec le reste. Ni le texte ni la position ne sortent du serveur ou ne sont enregistrés.

### Statistiques de conduite

Envoyées à [Sablier](../sablier/README.md) avec l'accord de la personne, sans aucun lieu. L'identifiant vient du téléphone : renvoyer une conduite ne la compte pas deux fois. En 503, le téléphone la garde. En 400, il ne la renvoie pas.

### Carte hors ligne

Virage télécharge les tuiles de Valhalla pour recalculer sans réseau. Leur version est la date de la carte : deux versions ne se mélangent pas.

## Données et licences

| Donnée | Source | Licence | Fréquence |
|---|---|---|---|
| Fond de carte, adresses | Géoplateforme IGN | Licence Ouverte 2.0 | en direct |
| Itinéraires, gares de péage | OpenStreetMap | ODbL | carte tous les 30 jours |
| Prix des carburants | data.economie.gouv.fr | Licence Ouverte | 1 heure |
| Marques des stations | Chiffrex, d'après OpenStreetMap | ODbL, citer les deux | 1 semaine |
| Hébergements | DATAtourisme | Licence Ouverte 2.0 | 1 semaine |
| Tarifs de péage | APRR | à confirmer | 30 jours |
| Radars | ministère de l'Intérieur | Licence Ouverte | 1 semaine |
| Sens des radars | Sécurité routière | non affichée, citer source et date | avec les radars |
| Incidents, trafic, bornage | Bison Futé, data.gouv.fr | Licence Ouverte | 5 minutes, ou en direct |
| Pluie | Open-Meteo | CC BY 4.0, usage non commercial | en direct |
| Bornes de recharge | base IRVE | Licence Ouverte | 1 jour |
| Parkings | transport.data.gouv.fr | ODbL | 1 semaine |

Un import remplace toute la table en une transaction. Vide ou coupé, il échoue et garde l'ancienne. Son erreur est dans `voyage_imports`.

Les tarifs et les gares de péage n'ont pas encore d'adresse (`ESCALE_PEAGES_TARIFS_URL`, `ESCALE_PEAGES_GARES_URL`) : tous les péages sont donc estimés. Les gares s'obtiennent par cette requête Overpass, à servir depuis un fichier :

```
[out:csv(::lat,::lon,name;true)][timeout:600];
area["ISO3166-1"="FR"][admin_level=2]->.fr;
node["barrier"="toll_booth"](area.fr);
out;
```

## Valhalla

```mermaid
flowchart LR
  A[Carte en service] -->|âge dépassé, la nuit| B[Reconstruction à côté]
  B -->|réussie| C[Remplacement, quelques secondes de coupure]
  B -->|échec ou mémoire pleine| A
```

- Premier démarrage : 1 à 3 heures, 10 à 16 Go de mémoire, environ 10 Go de disque.
- `VALHALLA_RECONSTRUCTION_JOURS` règle l'âge maximal, 0 pour ne jamais reconstruire. Il faut autant de mémoire que la première fois, en plus du service.
- À la main, avec coupure : supprimer le PBF du volume, mettre `VALHALLA_FORCE_REBUILD=True`, redéployer, attendre, remettre `False`.

## Mise en service

1. Vault : `AEGIS_TOKEN_ESCALE` et `ESCALE_ESTOMPE_TOKEN` dans `secret/escale`, `AEGIS_TOKEN_VIRAGE` dans `secret/virage`.
2. Déployer, attendre la carte de Valhalla.
3. Donner `escale:access` ou `virage:access`.

Variables : [`variables.toml`](../../variables.toml).
