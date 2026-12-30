# Tirelire

Suivi des comptes bancaires : savoir où part l'argent. Logo : [`logo/tirelire.svg`](logo/tirelire.svg).

```mermaid
flowchart LR
  PDF[Relevé PDF du CMB] --> I[Import contrôlé]
  B[Banque] --> EB[Enable Banking] --> S[Synchronisation]
  I --> O[(Opérations)]
  S --> O
  O --> C[Classement automatique]
  C -->|trouvé| P[Accueil, évolution, paiements réguliers]
  C -->|pas trouvé| Q[Question à la personne] --> C
  C <-->|nom et commune| N[API SIRENE de l'État]
```

| Où | Quoi |
|---|---|
| [`api/tirelire`](../../api/tirelire/README.md) | API Rust, base `tirelire` |
| [`openapi.yaml`](openapi.yaml) | routes et réponses, vérifiées par un test |
| `web/estompe/src/sections/tirelire` | interface ; appels et types dans `api.ts` |

## Droits et données personnelles

| Permission | Ouvre |
|---|---|
| `tirelire:access` | tout, pour ses propres comptes |
| `tirelire:bank` | commencer une liaison bancaire. Au responsable seulement, tant que le contrat avec Enable Banking n'est pas signé |

- **Cloisonnement** : chaque ligne porte le `sub` de son propriétaire et chaque requête le filtre. Ni partage, ni route d'administration. Seul `sirene_cache` est commun, avec des données publiques.
- **PDF** : lu en mémoire, jamais conservé. Restent son empreinte, les opérations et le rapport de contrôle.
- **IBAN** : chiffré (AES-256-GCM), retrouvé par une empreinte HMAC.
- **Journaux** : des nombres et des codes d'erreur, jamais un libellé, un montant, un commerçant ni un IBAN.

| Qui reçoit quoi | Reçoit | Ne reçoit jamais |
|---|---|---|
| API SIRENE | nom du commerçant, et commune pour une carte | montant, date, IBAN, tiers d'un virement, identité |
| Enable Banking | banque choisie, `state`, identifiants qu'il a donnés | identité plbls.fr, catégories, corrections |

## Import d'un relevé

Un relevé est enregistré seulement si tout concorde : débits, crédits, ancien et nouveau solde, aucune ligne inconnue. Sinon il est refusé avec le détail.

- `extraction.rs` transforme le PDF en mots placés sur la page, `cmb.rs` les lit. Une nouvelle banque ajoute son parseur à `import::BANQUES`.
- Les colonnes changent de place d'une page à l'autre : elles sont relues sur chaque page.
- Un crédit se reconnaît à sa colonne, jamais à sa section : un remboursement par carte est dans « Paiements par carte ».
- Renvoyer un relevé ne change rien. Pour le relire, le supprimer d'abord.

## Liaison bancaire

```mermaid
sequenceDiagram
  participant P as Personne
  participant T as Tirelire
  participant E as Enable Banking
  P->>T: choisir sa banque
  T->>E: demander un lien (state à usage unique, 30 min)
  E-->>P: page de sa banque
  P->>T: retour avec code et state
  T->>E: échanger le code contre une session
  loop toutes les 6 h, ou à la demande
    T->>E: lire les opérations depuis 10 jours avant la dernière lecture
  end
```

- **Le relevé fait foi** : il remplace les opérations synchronisées de sa période. Une correction faite à la main sur l'une d'elles est perdue, celle d'un commerçant reste.
- Au retour, une session d'une autre personne fait refuser la liaison : un lien envoyé à quelqu'un ne donne pas accès à ses comptes.
- Seules les opérations comptabilisées, en euros, sont gardées. La référence de la banque, sinon une empreinte, évite les doublons.
- Sans clé valide, la liaison est désactivée et le reste fonctionne.

## Classement

La première règle qui s'applique décide. Une opération classée à la main n'est jamais modifiée.

```mermaid
flowchart TD
  A{Commerçant marqué ambigu ?} -->|oui| Q[Question, ou catégorie déjà donnée]
  A -->|non| B{La personne a classé ce commerçant ?}
  B -->|oui| R[Sa catégorie]
  B -->|non| C{Type connu : prêt, épargne, salaire, impôts, frais ?}
  C -->|oui| T[Catégorie du type]
  C -->|non| D{Code d'activité SIRENE clair ?}
  D -->|oui| N[Catégorie du code]
  D -->|non| Q
```

- Catégories fixes dans `categories.rs`, mots reconnus dans `classement.rs`, codes d'activité dans `naf.rs`.
- Codes volontairement ambigus : station-service, tabac, hypermarché, grand magasin, vente à distance, siège social.
- La recherche SIRENE tourne en tâche de fond. Le nombre de questions baisse donc quelques secondes après un import.
- Un résultat « non trouvé » est retenté après 30 jours. Une panne n'est jamais mise en cache.

## Calculs

| Notion | Règle |
|---|---|
| Date comptée | date d'achat pour une carte, sinon date d'opération |
| Période | mois calendaire, jour fixe (1 à 28) ou jour de paie |
| Période complète | finie, et couverte sans trou par les relevés ou la synchronisation |
| Dépense d'une catégorie | débits moins crédits : un remboursement se déduit |
| À classer | débits sans catégorie. Un crédit sans catégorie n'est compté nulle part |
| Moyenne | trois dernières périodes complètes |
| Paiement mensuel | au moins 3 débits proches, espacés de 25 à 35 jours |
| Paiement annuel | au moins 2, espacés de 350 à 380 jours |

En mode paie, un mois sans revenu reprend le dernier jour de paie connu. Montants en centimes partout.

## Mise en service

1. Créer la base `tirelire` et le secret `secret/tirelire` de Vault.
2. Générer `TIRELIRE_CHIFFREMENT_CLE` (`openssl rand -base64 32`) et **en garder une copie hors de Vault** : la perdre rend les IBAN illisibles.
3. Donner `tirelire:access` dans Administration › accès.
4. Pour la liaison bancaire : enregistrer l'application chez Enable Banking (Production), avec `TIRELIRE_PUBLIC_URL` suivi de `/bank/callback` comme retour et de `/privacy` et `/terms` comme pages légales, y lier ses comptes, puis renseigner `TIRELIRE_ENABLEBANKING_APP_ID` et `TIRELIRE_ENABLEBANKING_KEY`.

Variables : [`variables.toml`](../../variables.toml) et [`deploy/tirelire/.env.example`](../../deploy/tirelire/.env.example). Les migrations `0001` à `0003` sont déjà appliquées en production : ne pas les modifier.
