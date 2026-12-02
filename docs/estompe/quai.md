# Alertes de Quai poussées par Estompe

Quai (supervision de la plateforme, [docs/quai](../quai/README.md#alertes)) envoie ses alertes aux canaux `estompe_push` par Estompe, qui
les pousse sur les appareils déjà abonnés aux notifications (Web Push par VAPID, FCM pour l'app Android) des comptes qui ont une
permission de Quai. La route est dans le bloc `notifications` (`api/estompe/blocks/notifications/src/quai.rs`) : `BLOCK_NOTIFICATIONS=false`
la retire.

## Route

`POST /internal/quai/notify` avec `Authorization: Bearer <QUAI_ESTOMPE_TOKEN>`, de serveur à serveur. La route n'est joignable que par
le réseau interne : comme les autres `/internal/*`, elle doit rester bloquée par le reverse proxy public
([docs/security](../security/security.md)). Quai, binaire de l'hôte, joint `estompe-api` par l'IP Docker de son conteneur
(`QUAI_ESTOMPE_SERVICE`, `QUAI_ESTOMPE_PORT`, [docs/quai](../quai/README.md#alertes)), jamais par l'adresse publique. Corps :

```json
{"permission": "quai:read", "title": "Quai : Disque", "body": "[critique] Disque : disque à 95 %", "tag": "alerte-7"}
```

Réponse `200 {"accounts": 1, "devices": 2}` : comptes retenus et appareils auxquels l'envoi est lancé (en tâche de fond, comme les
notifications de messages : un appareil expiré est retiré).

- `permission` : seulement une permission de l'application `quai` (`quai:<clé>`, minuscules, chiffres, `.`, `-`, `_`) : Quai ne peut pas
  viser les détenteurs d'une autre permission.
- `title` : 1 à 200 caractères ; `body` : 3000 au plus ; `tag` (facultatif) : 64 caractères au plus en minuscules, chiffres et tirets,
  préfixé par `quai-` (`quai` sans lui) ; une notification de même étiquette remplace la précédente sur l'appareil.
- Destinataires : les comptes qui ont au moins un abonnement push (`push_subscriptions`), dont aegis dit qu'ils ont la permission
  (`POST /v1/check/batch` avec `AEGIS_TOKEN_ESTOMPE`, 500 `sub` par appel, [docs/aegis](../aegis/integration.md)). Ni le statut « ne pas
  déranger » ni les réglages de notifications des messages ne s'appliquent : ce sont des alertes d'exploitation. Une personne connectée
  les reçoit aussi sur ses appareils.
- Charge poussée : celle des notifications de messages, avec `kind: "quai"`, `url: "/#/quai"` ; urgente en Web Push.

| Statut | Cas |
|---|---|
| 404 | `QUAI_ESTOMPE_TOKEN` absent de la configuration : route coupée |
| 401 | jeton absent ou faux (comparaison en temps constant) |
| 400 | permission hors de `quai`, titre vide ou trop long, texte ou étiquette invalide |
| 501 `no_push` | ni VAPID ni FCM configuré |
| 503 `aegis_unavailable` | aegis injoignable ou en erreur : rien n'est envoyé |

La route ne relève d'aucune permission d'Estompe (`HORS_PERMISSION` du catalogue) : elle n'a pas de session, seul le jeton l'ouvre.

## Variables

| Variable | Rôle |
|---|---|
| `QUAI_ESTOMPE_TOKEN` | jeton attendu par `POST /internal/quai/notify` ; vide : route coupée (404) |

C'est un secret de Quai ([`deploy/quai/.env.example`](../../deploy/quai/.env.example)), lu aussi par `estompe-api` ; Quai joint Estompe par
`QUAI_ESTOMPE_SERVICE` et `QUAI_ESTOMPE_PORT` ([`plbls.env`](../../plbls.env)).
