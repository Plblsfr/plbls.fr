# Dictée vocale

Un micro dans la zone de message, dans l'IA locale et dans les notes de Griffon écrit ce que la personne dit, au fil de la voix.
Modèle : Nemotron 3.5 ASR Streaming (export ONNX int8, tranches de 560 ms) avec sherpa-onnx 2.0.4, en français, le même sur le serveur et sur l'appareil.

## Où le texte est calculé

| Où | Serveur | Appareil |
|---|---|---|
| Messages, notes, sur le web | oui | non |
| Messages, notes, dans les apps Windows et Android | oui | si le serveur ne répond pas ou est plein, et si le modèle est installé |
| IA locale | jamais | oui |

Le choix se fait à chaque dictée, sans question. Le micro enregistre dès l'appui, et le client garde le son en mémoire jusqu'à la fin : si la connexion
tombe, il le rejoue sur l'appareil. Sans modèle installé, le texte déjà écrit reste et un message prévient. Quand rien n'est possible, le bouton est grisé et donne la raison.
Une dictée dure 5 minutes au plus. Le micro du clavier du téléphone garde la dictée du système : une app ne peut pas le remplacer.

## Serveur

`api/estompe/dictee` (service `dictee`, image `ghcr.io/plblsfr/estompe-dictee`) contient le moteur et le modèle, vérifiés par SHA-256 à la construction, avec leurs licences dans `/app/licences` (le modèle est sous OpenMDW-1.1, qui demande seulement de joindre la licence et les mentions d'origine). Il n'est joint que par `estompe-api`.
Le bloc `dictee` de l'API ouvre `GET /ws/dictee?ticket=…` (ticket de `POST /ws-ticket`), relaie le son et le texte, et refuse une deuxième dictée de la même personne. Le son n'est ni enregistré ni journalisé.

- Client vers serveur : trames binaires, PCM 16 bits petit-boutiste, mono, 16 kHz, 64 Kio au plus ; puis une trame texte `fin`.
- Serveur vers client : `{"texte": "…", "fin": false}`, où `texte` est tout le texte depuis le début (il remplace le précédent). `fin: true` termine.
- Refus : 401 `bad_ticket`, 409 `dictation_active`, 501 `dictation_disabled` (`DICTEE_URL` vide), 503 `dictation_busy`.

| Variable (`plbls.env`) | Rôle | Défaut |
|---|---|---|
| `BLOCK_DICTEE` | active la dictée par le serveur | `true` |
| `DICTEE_URL` | adresse du service | `ws://dictee:8080/dictee` |
| `DICTEE_FILS` | fils de calcul par dictée | 2 |
| `DICTEE_SIMULTANEES` | dictées en même temps | 2 |
| `DICTEE_DUREE_MAX` | durée maximale, en secondes | 300 |

Mesuré sur un Xeon à 2,3 GHz (4 cœurs) : 4,3 fois plus vite que la voix seule, 3,3 fois avec deux dictées ; environ 1 Go de mémoire. Sous 3 fois sur un autre serveur, passer
`DICTEE_SIMULTANEES` à 1 ; sous 1,5 fois, `BLOCK_DICTEE=false` : seules les apps gardent la dictée.

## Appareil

`apps/estompe/crates/core/src/dictee.rs` télécharge le modèle et le moteur (environ 700 Mo) quand la personne l'accepte, depuis le micro ou Paramètres › Voix et vidéo. Le téléchargement reprend après une coupure
et chaque fichier est vérifié par SHA-256. Le modèle est chargé à la première dictée locale et libéré après 3 minutes sans dictée.

## Code du front

`web/estompe/src/lib/dictee.svelte.ts` (choix, reprise, fin), `dictee-son.ts` et `dictee.worklet.ts` (micro), `dictee-zone.ts` (texte remplacé dans un champ), `components/BoutonDictee.svelte`.
