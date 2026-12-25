<script lang="ts">
  import { Icon } from '@plbls/ui-svelte'
  import { chercherLieux, type Lieu } from './geocodage'

  let { onchoix, placeholder = 'Ajouter une étape : ville, adresse…', label = 'Rechercher un lieu', valeur = '', note = '' }: { onchoix: (l: Lieu) => void; placeholder?: string; label?: string; valeur?: string; note?: string } = $props()

  let texte = $state('')
  $effect(() => { texte = valeur })
  let lieux = $state.raw<Lieu[]>([])
  let erreur = $state('')
  let actif = $state(-1)
  let ouvert = $state(false)
  let controle: AbortController | null = null
  const id = `voy-lieux-${Math.random().toString(36).slice(2, 8)}`

  async function chercher() {
    controle?.abort()
    erreur = ''
    actif = -1
    const q = texte.trim()
    if (q.length < 3) { lieux = []; return }
    const c = new AbortController()
    controle = c
    try {
      await new Promise((ok, ko) => { const t = setTimeout(ok, 250); c.signal.addEventListener('abort', () => { clearTimeout(t); ko(c.signal.reason) }) })
      const r = await chercherLieux(q, c.signal)
      if (controle === c) { lieux = r; ouvert = true }
    } catch (e) {
      if (controle === c && !(e instanceof DOMException && e.name === 'AbortError')) { lieux = []; erreur = 'Recherche de lieux indisponible : touche la carte pour poser un point.' }
    }
  }

  function choisir(l: Lieu) {
    onchoix(l)
    texte = valeur
    lieux = []
    ouvert = false
  }

  function touche(e: KeyboardEvent) {
    if (!lieux.length) return
    if (e.key === 'ArrowDown') { e.preventDefault(); actif = (actif + 1) % lieux.length; ouvert = true }
    else if (e.key === 'ArrowUp') { e.preventDefault(); actif = (actif - 1 + lieux.length) % lieux.length }
    else if (e.key === 'Enter' && actif >= 0) { e.preventDefault(); choisir(lieux[actif]) }
    else if (e.key === 'Escape') { if (ouvert) e.preventDefault(); ouvert = false }
  }
</script>

<div class="voy-recherche">
  <label class="voy-recherche-champ">
    <Icon name="cherche" size={16} />
    <span class="v-sr">{label}</span>
    <input type="search" role="combobox" aria-expanded={ouvert && lieux.length > 0} aria-controls={id} aria-autocomplete="list" aria-activedescendant={actif >= 0 ? `${id}-${actif}` : undefined} autocomplete="off" maxlength="120" {placeholder} bind:value={texte} oninput={() => void chercher()} onkeydown={touche} />
  </label>
  {#if ouvert && lieux.length}
    <ul class="voy-lieux" role="listbox" {id} aria-label="Lieux trouvés">
      {#each lieux as l, i (i)}
        <li id="{id}-{i}" role="option" aria-selected={i === actif}><button type="button" tabindex="-1" class="voy-lieu" onclick={() => choisir(l)}><strong>{l.nom}</strong>{#if l.detail}<span class="voy-lab"> · {l.detail}</span>{/if}</button></li>
      {/each}
    </ul>
  {/if}
  {#if erreur}<p class="voy-lab" role="status">{erreur}</p>{:else if note}<p class="voy-lab">{note}</p>{/if}
</div>
