# Téléchargements

**Tout fichier enregistré passe par `telecharger()`** (`web/estompe/src/lib/telechargements.svelte.ts`), jamais par un lien `<a download>`.

```mermaid
flowchart TD
  T["telecharger()"] --> Q{« Demander où enregistrer » ?}
  Q -->|oui, défaut sur ordinateur| F[Fenêtre « Enregistrer sous »]
  Q -->|non, défaut sur téléphone| D[Dossier choisi, sinon celui du système]
  F & D --> P[Avancement, temps restant, annulation]
  P --> N[Notification avec la durée]
```

| Plateforme | Fenêtre | Dossier par défaut | Transfert |
|---|---|---|---|
| Web | Chromium sur ordinateur seulement | non, le navigateur décide | `fetch` ; au-delà de 512 Mo sans fenêtre, confié au navigateur |
| Windows | oui | oui | Rust, `telechargements.rs` |
| Android | oui | oui | gestionnaire du système, ou l'app si un dossier est choisi |

- Un fichier existant n'est jamais remplacé : « nom (1).ext ».
- Windows : le fichier s'écrit en `nom.partiel`, puis prend son nom. L'interface ne peut écrire qu'à un endroit réservé par Rust, jamais à un chemin de son choix.
- Une pièce jointe passe par un lien signé : Rust n'a ni cookie ni jeton.
