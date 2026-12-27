<script lang="ts">
  import { Bouton, BoutonIcone, confirmer } from '@plbls/ui-svelte'
  import { modeleDictee, type Dictee } from '../lib/dictee.svelte'
  import { notify } from '../lib/ui'

  let { dictee, commencer, texte = false, class: classe = '' }: { dictee: Dictee; commencer: () => (texte: string) => boolean; texte?: boolean; class?: string } = $props()

  const label = $derived(dictee.phase === 'ecoute' ? 'Arrêter la dictée' : dictee.phase === 'fin' ? 'Fin de la dictée…' : 'Dicter')
  const raison = $derived(dictee.actif ? '' : dictee.raison)
  const etat = $derived(dictee.actif ? 'dictee-active' : raison ? 'dictee-grisee' : '')
  const icone = $derived(dictee.actif ? 'stop' : 'dictee')

  async function presser() {
    if (dictee.phase === 'fin') return dictee.abandonner()
    if (dictee.actif) return dictee.arreter()
    if (!raison) return dictee.demarrer(commencer())
    if (!dictee.aInstaller) return notify.info(raison)
    const oui = await confirmer({ titre: 'Dicter sur cet appareil ?', message: `La dictée a besoin d’un téléchargement de ${modeleDictee.poids}, une seule fois. Ta voix reste ensuite sur cet appareil.`, action: 'Télécharger' })
    if (oui) void modeleDictee.installer()
  }

  const commun = $derived({ 'aria-disabled': raison && !dictee.aInstaller ? true : undefined, title: raison ? `Dicter : ${raison}` : label, onmousedown: (e: MouseEvent) => e.preventDefault(), onclick: () => void presser() })
</script>

{#if dictee.visible}
  {#if texte}
    <Bouton variante="contour" compact {icone} {...commun} class="dictee-bouton {etat} {classe}">{label}</Bouton>
  {:else}
    <BoutonIcone {icone} {label} titre={commun.title} {...commun} class="dictee-bouton {etat} {classe}" />
  {/if}
{/if}

<style>
  :global(.dictee-bouton.dictee-grisee) { opacity: 0.45; }
  :global(.dictee-bouton.dictee-active.dictee-active.dictee-active) { background: var(--danger-fond); color: var(--danger); }
  @media (prefers-reduced-motion: no-preference) {
    :global(.dictee-active > .icon) { animation: dictee-pouls 1.2s ease-in-out infinite; }
  }
  @keyframes -global-dictee-pouls { 50% { opacity: 0.45; } }
</style>
