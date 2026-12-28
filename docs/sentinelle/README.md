# Sentinelle

Rassemble les journaux de tous les backends Rust de plbls.fr, y repère les erreurs et les accès anormaux, et les montre dans
l'Administration d'Estompe. Routes : [`openapi.yaml`](openapi.yaml). Code : [`api/sentinelle`](../../api/sentinelle/README.md).
La disponibilité des sites est suivie par Vigie, le NAS par Grenier.

## Envoi

Chaque service envoie lui-même ses lignes (« Journaux » de [`deploy/README.md`](../../deploy/README.md)) à `POST /internal/logs`, par le réseau interne,
par lots de 500 lignes ou toutes les 5 secondes, avec `SENTINELLE_TOKEN`. Sentinelle n'a aucun accès à Docker.

- L'envoi ne ralentit jamais un service : au plus 10 000 lignes attendent en mémoire, les suivantes restent seulement dans les journaux de Docker.
- Si Sentinelle est arrêtée, le lot est renvoyé toutes les 10 secondes ; un lot reçu mais dont la réponse s'est perdue peut arriver deux fois.
- Les lignes des dernières secondes avant l'arrêt ou le plantage complet d'un service peuvent ne rester que dans Docker.
- Le détail des échanges d'Estompe (corps des messages courts) n'est jamais envoyé : seule la ligne de la requête l'est.
- N'envoient rien : `dictee` (réseau isolé), Redis, LiveKit, nginx et les autres images tierces.

## Anomalies

Cherchées chaque minute. Une anomalie du même sujet revenue en moins d'une heure prolonge la précédente ; elle est « en cours » tant que sa dernière
ligne a moins de 15 minutes. Les règles sont dans `api/sentinelle/src/anomalies.rs`.

| Règle | Seuil |
|---|---|
| Plantage (`crash`) | une panique d'un service |
| Erreurs (`errors`) | 10 réponses 5xx d'un même service en 5 minutes |
| Refus répétés (`refused`) | 30 réponses 401, 403 ou 429 à une même adresse IP en 10 minutes, tous services confondus |
| Recherche de pages (`scan`) | 20 adresses inconnues différentes demandées par une même adresse IP en 10 minutes |

Sentinelle n'envoie aucune alerte et ne bloque personne. Une adresse IP partagée (entreprise, opérateur mobile) peut dépasser un seuil sans malveillance.

## Affichage et conservation

La section « Sécurité » de l'Administration (`https://plbls.fr/#/admin/sentinelle`) apparaît avec la permission aegis `sentinelle:admin` (fermée par
défaut), si l'image web a `SENTINELLE_PUBLIC_URL` : anomalies, erreurs fréquentes, activité de chaque service, et journal filtrable par service,
gravité, texte, adresse IP, compte ou requête. Code : `web/estompe/src/sections/sentinelle`.

Les lignes courantes sont gardées 7 jours, les refus et les erreurs 30 jours, les anomalies 30 jours. Changer une durée : aussi dans
`web/estompe/public/confidentialite.html`.

## Mise en service

1. Base `sentinelle` sur le PostgreSQL partagé (les tables sont créées au démarrage).
2. Dans Vault et dans les variables de la stack : `AEGIS_TOKEN_SENTINELLE` (`secret/sentinelle`) et `SENTINELLE_TOKEN` (`secret/commun`, une longue valeur
   aléatoire). Tous les backends Rust lisent le second, aegis le premier : redéployer toute la stack.
3. Route `api.plbls.fr/sentinelle` vers `sentinelle-api` port 8080, chemin retiré avant de transmettre. La réception des journaux y est donc joignable, protégée par le jeton.
4. Permission `sentinelle:admin` dans Administration › accès d'Estompe.
