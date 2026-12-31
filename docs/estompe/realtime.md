# Temps réel (WebSocket)

Un WebSocket par client, pour **recevoir**. Tout envoi passe par l'API REST.

## Connexion

```mermaid
sequenceDiagram
  participant C as Client
  participant A as API
  C->>A: POST /ws-ticket (cookie ou Bearer)
  A-->>C: ticket, 30 s, un seul usage
  C->>A: /ws?ticket=…&platform=…&v=…
  A-->>C: ready
  loop chaque minute
    C->>A: renew, avec un nouveau ticket
    A-->>C: renewed
  end
  Note over A: revérifie la session et l'accès toutes les 2 min
```

| Fermeture | Raison | Le client |
|---|---|---|
| 4401 | session expirée | renouvelle sa session, puis se reconnecte |
| 4403 | accès retiré, ou aegis injoignable depuis plus de 10 minutes | affiche « accès refusé » |
| autre | client trop lent (64 évènements en attente), réseau | se reconnecte |
| 426 à l'ouverture | version trop ancienne | demande la mise à jour |

**Après chaque reconnexion, recharger** l'historique ouvert et les notifications : rien n'est rejoué.

Chaque trame est `{"type": "…", "data": …}`. `{"type":"ping"}` reçoit `{"type":"pong"}`.

## Règles communes

- **`rev`** (cinéma, musique, vidéo, dessin) : les états peuvent arriver dans le désordre. Ignorer un état dont `rev` est plus petite que la dernière appliquée.
- **Images** : ajouter `?v=<version>` à l'adresse, sinon le navigateur garde l'ancienne un jour. Version 0 : image retirée.
- **`reactions[].me`** d'un message reçu vaut pour son auteur, pas pour le destinataire. Garder les siennes, tenues par `reaction.updated`.
- **Conversation inconnue** : un `message.created` avec un nouveau `dm_id` fait recharger `GET /dms`, `GET /avatars` et `GET /statuses`.
- « Contacts » : les personnes qui partagent un serveur ou une conversation.

## Évènements

**Compte et présence**

| Type | Reçu par | `data` |
|---|---|---|
| `ready` | soi | `{user_id}`, toujours le premier |
| `presence.snapshot` | soi | `{online: [user_id], activities: {user_id: jeu}}` |
| `presence` | contacts | `{user_id, online}` |
| `status.updated` | contacts et soi | `{user_id, status}` : `online`, `idle`, `dnd` |
| `activity.updated` | contacts et soi | `{user_id, name}` : jeu en cours, `null` pour aucun. À renvoyer après chaque connexion |
| `avatar.updated` | contacts et soi | `{user_id, version}` |
| `banner.updated` | contacts et soi | `{user_id, color}`, vide : couleur du rôle |
| `notify_settings.updated` | soi | comme `GET /me/notify-settings` |
| `blocked.updated` | soi | `{user_id, pseudo, blocked}` : personne bloquée ou débloquée |
| `notification` | soi, app ouverte (sinon push) | `{title, body, tag, url, conv?, msg?, kind, silent, sender?, room?, text?, attach?}`, déjà décidée par le serveur. `kind` : `dm`, `mention`, `channel`, `voice`. Ne pas l'afficher si `conv` est à l'écran |
| `pong`, `renewed` | soi | réponses à `ping` et `renew` |

**Messages**, reçus par qui voit la conversation

| Type | `data` |
|---|---|
| `message.created`, `message.updated` | un `Message` complet |
| `message.deleted` | `{id, channel_id, dm_id}` |
| `messages.deleted` | `{channel_id, ids}` |
| `reaction.updated` | `{message_id, emoji, user_id, pseudo, added}` |
| `mention` | un `Message`, à la personne mentionnée ; `group_mention: true` pour @tous et @présents |
| `poll.voted` | `{message_id, user_id, options, counts}` |
| `poll.closed` | `{message_id, closes_at}` |
| `typing` | `{channel_id\|dm_id, user_id, pseudo}`, à montrer 5 secondes |
| `read.updated` | `{channel_id\|dm_id, user_id, pseudo, last_id, read_at}` ; pour soi-même, vider la pastille |

**Serveurs**, reçus par les membres

| Type | `data` |
|---|---|
| `server.updated`, `server.deleted` | `{id, name}`, `{id}` |
| `server_icon.updated` | `{id, version}` |
| `server_avatar.updated` | `{server_id, user_id, version}`, 0 : retour à la photo globale |
| `channel.created` | `{server_id, channel, after}`, `after` vide : à la fin |
| `channel.updated`, `channel.deleted` | `{server_id, id, name}`, `{server_id, id}` |
| `channel.reordered` | `{server_id, kind, ids}` |
| `roles.updated` | `{server_id, user_id?}` : recharger `GET /servers/{id}` et oublier les salons absents. Seul signal quand on perd la vue d'un salon |
| `member.joined` | `{server_id, member: {id, pseudo, online}}` : recharger le serveur, les avatars et les statuts |
| `member.left` | `{server_id, user_id, kind?, reason?, until?}`, `kind` : `kick` ou `ban` |
| `member.timeout` | `{server_id, user_id, until, reason}`, `until` nul : levée |
| `member.warned` | `{server_id, reason}`, au membre seul |
| `member.nickname` | `{server_id, user_id, nickname}` |
| `emoji.updated`, `sound.updated` | `{server_id}` : recharger `GET /emojis`, `GET /sounds` |

**Vocal**, reçus par qui voit le salon

| Type | `data` |
|---|---|
| `voice.state` | `{server_id, channel_id, user_id, pseudo, joined, at}` |
| `voice.mod` | `{server_id, channel_id, user_id, mic_off, sound_off}` |
| `voice.moved` | `{server_id, from, to, by, to_name}`, au membre déplacé : rejoindre `to` avant de quitter `from`, en gardant micro et son. Un `roles.updated` le précède si le salon lui était fermé |
| `voice.disconnected` | `{server_id, channel_id}`, au membre |
| `sound.played` | `{server_id, channel_id, sound_id, user_id}` : chacun joue le son chez soi |

**Séances du vocal**, `{server_id, channel_id, state, now}`, `state` nul : arrêtée. On rejoint en route par le `GET` de la dernière colonne.

| Type | Contenu | Rejoindre |
|---|---|---|
| `watch.state` | « Regarder ensemble » | `/voice/{salon}/watch` |
| `cinema.state` | titres d'Entracte (`provider: "film"`), l'hôte pilote seul. Chacun ouvre son propre flux | `/voice/{salon}/cinema` |
| `music.state` | musique, avec `meta` et `auto` (lecture automatique) | `/voice/{salon}/music` |
| `draw.state` | partie de dessin. Le mot n'y est jamais avant la fin du tour | `/voice/{salon}/draw` |

Forme de `state` pour les trois premiers :

| Champ | Sens |
|---|---|
| `rev`, `playing`, `pos`, `rate`, `at` | position = `pos` + (heure − `at`) × `rate`. `now` corrige l'horloge du client |
| `provider`, `video`, `meta` | source, identifiant, titre. `meta` peut arriver après, avec la même `rev` |
| `host`, `host_only`, `by`, `by_id`, `act` | qui pilote, et la dernière action. `wait` : pause pour attendre `waiting`. `resume` : reprise |
| `queue`, `history`, `repeat`, `ready`, `waiting` | file, passé, répétition (`""`, `one`, `all`), qui est prêt |

**Dessin**

| Type | `data` |
|---|---|
| `draw.private` | `{rev, choices?, word?}`, au dessinateur seul |
| `draw.chat` | `{kind, from, pseudo, text, at}`, `kind` : `guess`, `chat`, `found`, `close` (au joueur seul), `chat_private` (à qui connaît le mot) |
| `draw.ops` | `{seq, ops[]}` : `stroke`, `undo`, `clear`. Appliquer par `seq` croissant ; s'il en manque un, relire la partie |

**Autres**

| Type | Reçu par | `data` |
|---|---|---|
| `videos.changed` | qui voit le salon | `{server_id, channel_id}` : recharger `GET /channels/{salon}/videos` |
| `changelog.published` | tous | une entrée de `GET /changelog` |
| `limits.updated` | tous | l'objet `limits` de `GET /me` |
| `events.updated` | tous | `{events}`, comme `GET /events` |

## Vocal

`POST /voice/{salon}/token` rend `{url, token, room, max_participants}`, à donner à `livekit-client`. 409 `voice_full` : salon plein. La vidéo demande `LIVEKIT_ALLOW_VIDEO=true`.

`GET /servers/{id}/voice` donne les présents, puis `voice.state` tient la liste. Les spectateurs d'un partage se lisent dans l'attribut LiveKit `watching` de chaque participant.
