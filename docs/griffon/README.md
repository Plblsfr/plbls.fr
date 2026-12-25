# Griffon

Prise de notes de plbls.fr. Une note est écrite en Markdown étendu et rangée dans des dossiers imbriqués. Les tags et les liens `[[note]]`
sont déduits du contenu. Griffon offre aussi la recherche plein texte, une corbeille de 30 jours, le partage en lecture ou en écriture
et des images et PDF joints. La lecture et l'écriture marchent hors ligne. Dans les apps Android et Windows, on peut dicter avec le
moteur de reconnaissance de l'appareil.

| Où | Quoi |
|---|---|
| [`api/griffon`](../../api/griffon/README.md) | API Rust (axum, sqlx), membre du workspace Cargo, base `griffon` de PostgreSQL |
| [`openapi.yaml`](openapi.yaml) | routes, vérifiées par un test : chaque route du code y figure, et rien d'autre |
| [`deploy/griffon/.env.example`](../../deploy/griffon/.env.example) | secrets du service `griffon-api` de [`deploy/docker-compose.yml`](../../deploy/docker-compose.yml) |
| `web/estompe/src/sections/griffon` | section Griffon de l'app Estompe, décrite dans [`web/estompe/README.md`](../../web/estompe/README.md) |

## Permission

Griffon se déclare à aegis par un manifeste (application `griffon`, renvoyé toutes les 10 minutes). Sa permission est fermée par défaut :

| Permission | Ouvre |
|---|---|
| `griffon:access` | tout Griffon : ses notes et ses dossiers, ceux qu'on lui a partagés, la recherche, la corbeille et les partages |

Chaque route relève de cette permission ou d'une exception motivée : la santé et `GET /me`. La table des routes l'impose
(`api/griffon/src/routes.rs`).

- Si aegis est injoignable, les routes soumises à la permission répondent 503 `aegis_unavailable`.
- Sans `AEGIS_TOKEN_GRIFFON`, tout est refusé.

Authentification : cookie de session du gateway ou `Authorization: Bearer` (apps natives), vérifié par `GET /auth/me` du gateway. Une
requête modifiante avec cookie doit porter une `Origin` de `GRIFFON_ALLOWED_ORIGINS`.

## Format

Le Markdown est la source : la note est enregistrée en Markdown, que l'éditeur d'Estompe relit et réécrit. Le sens est gardé, pas
toujours la forme : les puces s'écrivent `-`, les séparateurs `---`. Du HTML reste un bloc brut, affiché tel quel.

| Bloc | Syntaxe |
|---|---|
| titres | `#` à `######` |
| listes | `- `, `* `, `+ `, `1. ` ou `1) `, imbriquées par deux espaces |
| tâches | `- [ ] à faire`, `- [x] fait`, échéance facultative en fin de ligne : `📅 2026-12-31` |
| citation | `> texte` |
| encadré | `> [!genre] Titre` puis des lignes `> …`. Genres affichés : `note`, `info`, `astuce`, `important`, `attention`, `danger`. Un autre genre s'affiche comme `note`. |
| bloc repliable | encadré suivi de `-` (replié) ou `+` (déplié) : `> [!note]- Titre` |
| code | clôture ```` ``` ```` ou `~~~`, langue facultative |
| diagramme | bloc de code de langue `mermaid` : le diagramme s'affiche sous le code (seul, en lecture). Rendu dans l'app avec Mermaid, en mode strict ; une erreur de syntaxe s'affiche à la place. |
| note de bas de page | `[^1]: texte` en début de ligne, sur une ligne ; l'appel `[^1]` se place dans le texte. La commande « Note de bas de page » numérote la suivante et ajoute sa ligne en fin de note. |
| séparateur | `---`, `***` ou `___` |
| tableau | tableau Markdown (cellules séparées par des barres verticales, ligne de tirets sous l'en-tête), modifiable dans l'éditeur |
| image | `![texte](url)`. L'url est `https:` ou un fichier joint, `griffon:file/<id>`. |
| inclusion d'une note | `![[Titre]]` seul sur sa ligne |
| aperçu d'un lien | une adresse `https://…` seule sur sa ligne |

Dans le texte :
- liens entre notes : `[[Titre]]`, `[[Titre|libellé]]` ou `[[Titre#section]]` ;
- tags : `#mot`, avec lettres accentuées, chiffres, `-`, `_` et `/` ;
- appels de note de bas de page : `[^1]` (lettres et chiffres, jusqu'à 32 caractères) ;
- mise en forme Markdown habituelle : gras, italique, ~~barré~~, code, liens `[texte](https://…)` ;
- surlignage : `==texte==` (Ctrl+Maj+H ou bouton de la bulle).

Le serveur relit le contenu à chaque écriture, hors blocs et portions de code :
- `tags` : tags en minuscules, utilisés par la recherche par tag ;
- `links` : titres visés, en minuscules, qui donnent les rétroliens ;
- fichiers cités, pour savoir à quelle note appartient un fichier joint.

Un lien `[[Titre]]` désigne la note de ce titre parmi les notes visibles, sans tenir compte de la casse. Vers une note absente, le lien
s'affiche en pointillés ; l'ouvrir propose de créer la note. Dans l'éditeur, seules les adresses `https:`, `mailto:` et les routes
`#/griffon/` sont gardées.

## Dossiers, partage et corbeille

- Les dossiers s'imbriquent sans limite de profondeur. Une note sans dossier est à la racine.
- Partage : le propriétaire partage une note ou un dossier avec un compte qui a accès à Griffon, en lecture (`read`) ou en
  écriture (`write`), jusqu'à 200 partages. Estompe désigne le compte par son `sub` ; l'adresse e-mail exacte marche aussi. Un partage
  d'avant, fait par adresse, est rattaché au compte dès que son propriétaire relit ses partages.
  - Un partage de dossier vaut pour tout son sous-arbre.
  - Ce qu'un destinataire crée dans un dossier partagé appartient au propriétaire du dossier.
  - Seul le propriétaire partage, restaure, vide la corbeille et sort un élément du partage.
- Corbeille : un élément supprimé y reste `GRIFFON_CORBEILLE_JOURS` jours (30 par défaut), puis il est effacé par la purge horaire avec
  ses fichiers.
  - Mettre un dossier à la corbeille y met aussi son contenu.
  - Une restauration dont le parent est encore à la corbeille ramène l'élément à la racine.
  - Il n'y a pas d'historique des versions.

## Synchronisation et conflits

Les identifiants sont des UUID choisis par l'app. Une note ou un dossier se crée donc hors ligne, et une création rejouée renvoie
l'élément existant.

L'app d'Estompe garde une copie locale par compte (IndexedDB) et une file des écritures en attente. Elle rejoue cette file au retour du
réseau, puis appelle `GET /sync?since=<curseur>`.
- La réponse donne les éléments modifiés depuis le curseur et la liste complète des identifiants visibles.
- L'app oublie ce qui n'y figure plus.
- Si elle y trouve un identifiant inconnu, elle refait une synchronisation complète. C'est le cas d'un partage reçu ou d'un dossier
  déplacé dans un partage.

Chaque écriture de note porte la `version` lue. Si la note a changé depuis sur le serveur, rien n'est écrasé :
- le contenu envoyé devient une nouvelle note « <titre> (conflit <appareil>, <date>) » ;
- la réponse 409 renvoie les deux notes ;
- l'app signale la copie et l'ouvre.

## Dictée

La dictée existe seulement dans les apps natives, avec le moteur de reconnaissance de l'appareil. L'audio n'est pas conservé et ne
part vers aucun service. La dictée est en français ; le texte reconnu s'insère dans le bloc en cours. Il n'y a pas de dictée sur le web.

| Plateforme | Moteur |
|---|---|
| Android | `SpeechRecognizer.createOnDeviceSpeechRecognizer` (Android 12 et plus). Le bouton n'apparaît pas si l'appareil n'a pas de reconnaissance embarquée. |
| Windows | reconnaissance SAPI 5 dans le processus, grammaire de dictée française. Le bouton n'apparaît pas si la reconnaissance vocale française n'est pas installée dans Windows. |

## Chiffrement au repos

- Fichiers joints : ils sont chiffrés sur le volume `griffon-fichiers` en AES-256-GCM.
  - La clé est dérivée de `GRIFFON_CHIFFREMENT_CLE` (32 octets en base64, dans Vault).
  - L'identifiant du fichier sert de données associées, si bien qu'un fichier déplacé sous un autre nom ne s'ouvre pas.
  - Si la clé est perdue, les fichiers sont perdus.
- Notes : le titre et le contenu restent en clair dans PostgreSQL, car la recherche plein texte se fait dans la base. Leur protection
  au repos est celle du disque du serveur de base de données.
