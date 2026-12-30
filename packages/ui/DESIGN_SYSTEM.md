# Design system « surligneur »

Blanc cassé, noir, rose pastel en aplat. **Le rose ne décore pas : il surligne** un mot, l'onglet actif, le survol. Ni dégradé, ni verre.

Valeurs exactes : [`_tokens.scss`](src/scss/_tokens.scss). Thèmes et dessin de Plbls par-dessus : [direction artistique](../../docs/estompe/direction-artistique.md).

## Couleurs

| Jeton | Rôle |
|---|---|
| `--creme`, `--creme-creux` | fond de page, fond en creux |
| `--noir`, `--gris` | texte, texte secondaire |
| `--surface`, `--trait` | panneaux et champs, bordures |
| `--rose` | l'aplat signature |
| `--rose-fonce` | **aplats et bordures seulement**, contraste trop faible pour du texte |
| `--rose-texte` | **dès qu'il y a du texte** |

```css
.message-erreur {
  color: var(--rose-texte);
  border-color: var(--rose-fonce);
}
```

## Thème sombre

`data-theme="dark"` ou `"auto"` sur `<html>`. Les jetons gardent leur nom et changent de valeur : un composant n'a rien à écrire. **Jamais de couleur en dur.**

## Formes

| Jeton | Usage |
|---|---|
| `--rayon-s`, `--rayon`, `--rayon-l`, `--rayon-xl` | plus l'objet est grand, plus le coin est rond |
| `--rayon-pilule` | boutons, onglets, puces, badges |
| `--ombre-1`, `-2`, `-3` | posé, menu, modale |
| `--focus`, `--halo` | anneau de focus, jamais retiré ; halo des champs |
| `--duree`, `--ressort` | transitions, appuis |
| `--marge`, `--espace-1` à `--espace-16` | gabarits de page |

Titres en Bricolage Grotesque (`--font-titre`), texte en Instrument Sans (`--font-texte`).

## Logo

Un P en Bricolage Grotesque 800, dans un pavé carré, suivi de « plbls ». Lettres vectorisées. Ne pas recolorer, étirer, ni faire déborder le P.

| Thème | Pavé | P | Mot |
|---|---|---|---|
| Clair | `#f4c7d5` | `#101010` | `#101010` |
| Sombre | `#2a2624` | `#f4c7d5` | `#faf6f3` |

## Composants

- Classes `plbls-bloc__élément` et `plbls-bloc--variante`, états `is-active`, `is-open`, `is-busy`, `is-over`.
- Balisage de référence en tête de chaque fichier de [`src/scss/components`](src/scss/components), démo dans `docs/index.html`, fiches dans [`COMPOSANTS.md`](../ui-svelte/COMPOSANTS.md).
- Infobulles : `data-plbls-tooltip`.

**Ajouter une pièce**, après avoir [cherché si elle existe](../ui-svelte/README.md#avant-de-créer) :

1. `src/scss/components/_<nom>.scss`, déclaré dans `src/scss/plbls-ui.scss`.
2. Un web component dans `src/js/components/`, exporté par `src/js/index.js`, si elle a un comportement.
3. Sa fiche dans `packages/ui-svelte/doc/classes.ts` : un test échoue sans elle.
4. Sa démo dans `docs/index.html`, et une ligne dans `CHANGELOG.md`.

## Accessibilité

Contraste AA, focus gardé dans les modales, menus et onglets au clavier, erreurs annoncées en `assertive`, vrais `<input>`, animations réduites si le système le demande.
