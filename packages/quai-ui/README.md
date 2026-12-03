# @plbls/quai-ui

Écrans Svelte de [Quai](../../docs/quai/README.md) et leur logique, partagés par deux hôtes : la section Quai d'Estompe
(`web/estompe/src/sections/quai`) et la console locale servie par Quai lui-même (`web/quai-console`). Une seule interface à maintenir.
Espace npm du dépôt, sans build : les sources (`src/index.ts`) sont compilées par l'application qui les importe.

| Fichier | Rôle |
|---|---|
| `QuaiEcrans.svelte` | aiguillage par `section` et `id` (vue d'ensemble, fiche d'un service, nouveau service et modification d'un service, coffre, registre, DNS, sauvegardes et leurs réglages, sondes, alertes, journal, import) |
| `Quai*.svelte` | écrans et onglets (déploiement, logs, métriques, restauration, règles d'alerte…) |
| `quai.ts`, `surveillance.ts`, `alertes.ts` | client des routes de Quai (`quaiApi`…) et calculs purs, testés par vitest ; `LIENS_QUAI`, `liensQuai`, `lienQuaiActif` pour le menu de l'hôte |
| `QuaiServiceFormulaire.svelte`, `definition.ts` | formulaire d'un service : `POST /services` (section `service-nouveau`) ou `PUT /services/{name}` pré-rempli par `GET` (section `service-modifier`, `id` = nom) ; `formulaireService` et `definitionDuFormulaire` convertissent sans ajouter de champ absent, `validerService` reprend les règles simples du serveur, `champErreurServeur` range un refus 400/409 sous son champ ; « Partir d'un docker compose » lit le collage par l'aperçu d'import (`composeComplet`, `formulaireDepuisCompose`, `referencesCoffre`) et passe le collage à l'import complet (`transmettreCompose`) ; pour une image PostgreSQL (`imagePostgres`), section « dump d'initialisation » : envoi brut du fichier (`quaiApi.envoyerDump`, après la création en mode nouveau service), consultation et suppression |

Sections de `QuaiEcrans` : celles de `LIENS_QUAI`, plus `service` (fiche), `service-nouveau` et `service-modifier` (`SECTIONS_SERVICE`, toutes rattachées
à la vue d'ensemble dans le menu) et `backups/reglages`. Le routeur de l'hôte doit les connaître toutes, sinon le lien direct ramène à la vue d'ensemble.
| `quai.svelte.ts` | `SuiviDeploiement`, `SuiviLogs` : flux SSE lus par le `flux` de l'hôte |
| `hote.ts` | interface d'injection (`HoteQuai`) et `installerHoteQuai` |
| `client.ts` | `clientFetch` : client `ClientQuai` sur `fetch` (base, en-têtes, `credentials`, délai, rappel sur 401 ; un corps `Blob` part brut, avec un délai de six heures), `ErreurQuai`, `messageErreur` |

## Interface d'injection

L'hôte appelle `installerHoteQuai(hote)` une fois, avant de monter `QuaiEcrans` ; les écrans ne lisent rien d'autre de l'application.

| Champ de `HoteQuai` | Contrat | Estompe (`adaptateur.ts`) | Console (`src/lib/hote.ts`) |
|---|---|---|---|
| `client.requete(methode, chemin, corps?)` | appel JSON à l'API de Quai ; rejette une `ErreurApiQuai` (`status`, `code`, `data`) | `requestAt(QUAI_URL, …)` : cookie du gateway ou Bearer | `clientFetch` en Bearer `qc_…` ; 403 `console_closed` ramène à l'écran « console fermée » |
| `client.flux(chemin, signal)` | flux brut d'une route SSE (`text/event-stream`), annulé par `signal` | `fluxAt` | même client |
| `notifications` | `ok`, `info`, `error(erreur, défaut?)`, `fail` | `notify` | toasts de `@plbls/ui` |
| `confirmer(demande)` | `Promise<boolean>` ; `titre`, `message`, `action`, `destructif`, `saisie` (valeur à retaper), `case` | `confirmer` d'Estompe | fenêtre `Confirmation.svelte` |
| `messageErreur(erreur, défaut?)` | texte affichable d'une erreur | `messageOf` | `messageErreur` du paquet |
| `navigation.lien(section?, id?)`, `navigation.aller(href)` | liens et navigation entre écrans | `#/quai/<section>/<id>` | `#/<section>/<id>` |
| `composants.Icone`, `Chargement`, `Fenetre` | icône (`NOMS_ICONES_QUAI`, `size`), indicateur de chargement, fenêtre modale (`title`, `wide`, `onclose`, `children`) | `Icon`, `Loader`, `Modal` | composants de la console |

Les permissions ne sont pas injectées : l'hôte passe `permissions` (`{ read, operate, admin }`, celles de `GET /me` de Quai) à
`QuaiEcrans`, qui masque les actions sans leur permission (l'API refuse de toute façon). Les styles non plus : les écrans emploient les
classes de `@plbls/ui` (`plbls-*`) et celles d'Estompe (`v-titre`, `v-note`, `v-tag`, `v-mono`…), que la console redéfinit dans
`web/quai-console/src/styles/kit.css`.

## Contrôles et version

`npm run check` (svelte-check), `npm run test` (vitest), `npm run lint` de l'espace ; en PR, un changement ici relance aussi les
contrôles et le build de `web/estompe` et de `web/quai-console`, et les tests de Quai avec la console embarquée (`docs/estompe/ci.md`).
Une fusion qui le touche monte la version de l'app d'Estompe et de `quai` (`scripts/estompe/version.mjs`), qui l'embarquent tous deux.
