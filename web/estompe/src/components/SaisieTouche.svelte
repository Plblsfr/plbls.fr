<script lang="ts">
  import { Bouton } from '@plbls/ui-svelte'
  import { tick } from 'svelte'
  import { combinaison, renonce, toucheSeule, touchesLisibles } from '../lib/touches'

  let { label, valeur, simple = false, note, verifier, onchoisir }: {
    label: string
    valeur: string
    simple?: boolean
    note?: string
    verifier?: (touche: string) => Promise<string>
    onchoisir: (touche: string) => void
  } = $props()

  let saisie = $state(false)
  let refus = $state('')
  let bouton = $state<HTMLButtonElement>()

  async function fermer() {
    saisie = false
    await tick()
    bouton?.focus()
  }

  async function capter(e: KeyboardEvent) {
    if (e.code === 'Tab') return
    e.preventDefault()
    e.stopPropagation()
    if (renonce(e)) return fermer()
    const touche = simple ? e.code : combinaison(e)
    if (!touche) return
    if (!simple && toucheSeule(touche)) {
      refus = 'Ajoute Ctrl, Alt ou Maj : seule, cette touche ne marcherait plus dans tes autres logiciels.'
      return
    }
    refus = ''
    await fermer()
    if (touche === valeur) return
    refus = (await verifier?.(touche)) ?? ''
    if (!refus) onchoisir(touche)
  }
</script>

<div class="p-ligne">
  <div class="p-grow">
    <span>{label} : <kbd class="v-kbd">{touchesLisibles(valeur)}</kbd></span>
    {#if refus}<p class="v-note st-refus" role="alert">{refus}</p>{:else if note}<p class="v-note">{note}</p>{/if}
  </div>
  {#if saisie}
    <input class="plbls-input st-champ" readonly aria-label="{label} : nouvelle touche" placeholder="Appuie sur les touches (Échap pour annuler)" onkeydown={capter} onblur={() => (saisie = false)} {@attach (n) => n.focus()} />
  {:else}
    <Bouton variante="contour" compact bind:element={bouton} aria-label="Changer" title="{label} : changer" onclick={() => { refus = ''; saisie = true }}>Changer</Bouton>
  {/if}
</div>

<style>
  .st-champ { flex: 0 1 330px; min-width: 0; }
  .st-refus { color: var(--danger); }
  p { margin: 4px 0 0; }
</style>
