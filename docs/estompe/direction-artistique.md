# Direction artistique

Du papier, de l'encre, un coup de surligneur rose. Les styles se posent au-dessus de [`@plbls/ui`](../../packages/ui/DESIGN_SYSTEM.md), sans toucher à `web/socle/vendor/plbls-ui`.

```mermaid
flowchart LR
  subgraph Ordinateur
    R["Rail : services, serveurs"] --- P["Panneau : ce qui est ouvert, puis le Dock"] --- C[Contenu] --- M["Marge : membres, épinglés (Ctrl+.)"]
  end
  subgraph Téléphone
    T[Tiroir unique] --- CT[Contenu] --- B["Barre d'onglets"]
  end
```

## Principes

1. **Le rose surligne** : l'actif, une mention, une sélection, la voix qui parle.
2. **Un seul Dock** : vocal, musique, mise à jour, ma carte.
3. **Tout passe par Ctrl K** : aller quelque part, lancer une action, chercher.
4. **Lisible sans couleur** : présence par formes, états doublés d'une icône, contraste AA, cibles de 44 px au toucher, focus visible.
5. **Rien en double** : [chercher avant de créer](../../packages/ui-svelte/README.md#avant-de-créer).

## Largeurs

| Largeur | Effet |
|---|---|
| moins de 1200 px | la marge passe par-dessus le contenu |
| moins de 900 px | tiroir et barre d'onglets |

Rail et panneau prennent jusqu'à 450 px : une page regarde la largeur de son volet (`@container`), pas celle de la fenêtre (`@media`).

## Où est quoi

| Fichier | Contenu |
|---|---|
| `packages/ui-svelte/src/styles/jetons.css` | thèmes et échelles |
| `packages/ui-svelte/src/styles/kit.css` | dessin des `plbls-*`, classes `v-*` |
| `web/socle/styles/gabarit.css` | rail, panneau, contenu, marge, Dock, tiroir |
| `web/socle/styles/app.css` | base commune |
| `web/apps/estompe/styles/` | messagerie et vocal |

Le reste est dans le `<style>` de chaque composant.

## Valeurs

| Sujet | Règle |
|---|---|
| Thèmes | Papier (`light`), Sépia (`sepia`), Fusain (`dark`), Nuit (`nuit`), noir pur (`oled`) ; `auto` choisit Papier ou Fusain |
| Rose | `--rose-fonce` pour aplats et traits, **`--rose-texte` dès qu'il y a du texte**, `--rose-doux` au survol |
| États | `--ok`, `--attention`, `--danger`, `--info` |
| Polices | Bricolage Grotesque (titres), Instrument Sans (texte), JetBrains Mono (heures, codes), hébergées sur place |
| Taille du texte | jamais sous 12 px (`--t-min`), une phrase jamais sous 14 px |
| Rayons | 6, 10, 14, 20, 28 et pilule |
| Hauteur | `--o1` posé, `--o2` menu, `--o3` fenêtre ; ordre par `--z-*` |
| Mouvement | `--d` (160 ms), `--d-l` (280 ms), seulement `transform` et `opacity`, coupé par « Réduire les animations » |
| Icônes | `Icon` de `@plbls/ui-svelte`, noms français |
| Densité | confortable : 15 px, avatar 36 px ; compacte : 14 px, sans avatar |
| Couleur d'un rôle | toujours par `couleurLisible` avant d'écrire un nom |
| Guillemets « » | taper une espace ordinaire, la construction la rend insécable |

Contrôles : `jetons.test.ts` (contraste de 4,5 au moins), `scripts/check-tailles.mjs` (12 px).
