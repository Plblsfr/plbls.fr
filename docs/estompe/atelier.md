# Atelier

`#/atelier` laisse chacun modifier une copie d'une page de Plbls, puis envoyer son idée.

```mermaid
flowchart LR
  B["npm run build"] --> C["dist/atelier : copie du build"]
  D["donnees/*.json, inventées"] --> C
  C --> E[La personne modifie : textes, styles, blocs, dessin]
  E --> S["Signalement « interface » : image avant, image après, détail des changements"]
  S --> T[Tanière › Signalements]
```

| Fichier de `web/plbls/atelier` | Rôle |
|---|---|
| `construire.mjs` | écrit la copie à la fin du build web ; `windows/` est un second build, pour Clips et l'IA |
| `pages.js`, `catalogue.js` | pages et blocs proposés |
| `copie/copie.js` | remplace le réseau et le stockage dans la copie |
| `copie/donnees/` | réponses des API, rien de réel |
| `copie/vivant.js`, `faux-livekit.js` | vocaux, films et dessin animés |
| `atelier.js`, `glisser.js` | gestes et calculs |

- La copie vient du build : rien à redessiner quand l'interface change.
- **Une page qui appelle une nouvelle route a besoin d'une réponse dans `copie/donnees/`.**
- `atelier.test.ts` échoue si un espace n'a aucune page, ou si un composant de la bibliothèque n'est pas proposé.
- `/atelier/` a sa propre CSP, sans accès à l'API. Les apps natives l'ouvrent depuis le site.
- Même limite que les signalements : cinq par heure.
- Contrôle complet : `npm run e2e:atelier`.
