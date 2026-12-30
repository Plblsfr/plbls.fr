<script lang="ts">
  import { Bouton, Icon, menuFrom, type MenuItem } from '@plbls/ui-svelte'
  import type { Genre } from './ia'
  import { ouvrirModeles } from './actions'

  let { options, actif, libelle, genre, desactive = false, suite = [], onchoisir }: {
    options: { valeur: string; label: string; note?: string }[]
    actif: string
    libelle?: string
    genre?: Genre
    desactive?: boolean
    suite?: MenuItem[]
    onchoisir: (valeur: string) => void
  } = $props()

  let bouton = $state<HTMLButtonElement>()
  const nom = $derived(libelle ?? options.find((o) => o.valeur === actif)?.label ?? 'Choisir une IA')

  function ouvrir() {
    if (!bouton) return
    menuFrom(bouton, [
      ...options.map((o) => ({ label: o.note ? `${o.label}, ${o.note}` : o.label, checked: o.valeur === actif, run: () => onchoisir(o.valeur) })),
      ...suite.map((x, i) => ({ ...x, sep: x.sep || (!i && !!options.length) })),
      ...(genre ? [{ label: 'Ajouter un modèle', sep: !suite.length && !!options.length, run: () => ouvrirModeles(genre) }] : []),
    ], true)
  }
</script>

<Bouton variante="contour" compact icone="etincelle" class="ia-choix" bind:element={bouton} disabled={desactive} aria-haspopup="menu" aria-label="Choisir l’IA : {nom}" onclick={ouvrir}><span class="v-ell">{nom}</span><Icon name="chevron" size={14} /></Bouton>
