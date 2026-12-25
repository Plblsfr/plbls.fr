<script lang="ts">
  import { ChampRecherche } from '@plbls/ui-svelte'
  import { tick } from 'svelte'
  import { chercherLieux, type Lieu } from './geocodage'

  let { onchoix, placeholder = 'Ajouter une étape : ville, adresse…', label = 'Rechercher un lieu', valeur = '', note = '' }: { onchoix: (l: Lieu) => void; placeholder?: string; label?: string; valeur?: string; note?: string } = $props()

  let texte = $state('')
  $effect(() => { texte = valeur })
  let lieux = $state.raw<Lieu[]>([])
  let erreur = $state('')
  let vide = $state('')
  let actif = $state(-1)
  let ouvert = $state(false)
  let racine = $state<HTMLElement>()
  let controle: AbortController | null = null
  const id = `voy-lieux-${Math.random().toString(36).slice(2, 8)}`

  async function monter() {
    if (typeof matchMedia !== 'function' || !matchMedia('(max-width: 720px)').matches) return
    await tick()
    if (racine?.contains(document.activeElement)) racine.scrollIntoView?.({ block: 'start' })
  }

  async function chercher() {
    controle?.abort()
    erreur = ''
    vide = ''
    actif = -1
    const q = texte.trim()
    if (q.length < 3) { lieux = []; return }
    const c = new AbortController()
    controle = c
    try {
      await new Promise((ok, ko) => { const t = setTimeout(ok, 250); c.signal.addEventListener('abort', () => { clearTimeout(t); ko(c.signal.reason) }) })
      const r = await chercherLieux(q, c.signal)
      if (controle !== c) return
      lieux = r
      ouvert = true
      actif = r.length ? 0 : -1
      vide = r.length ? '' : `Rien trouvé en France pour « ${q} ». Essaie la ville la plus proche, ou touche la carte.`
      void monter()
    } catch (e) {
      if (controle === c && !(e instanceof DOMException && e.name === 'AbortError')) { lieux = []; erreur = 'La recherche de lieux ne répond pas : touche la carte pour poser un point.' }
    }
  }

  function choisir(l: Lieu) {
    controle?.abort()
    onchoix(l)
    texte = valeur
    lieux = []
    ouvert = false
  }

  function touche(e: KeyboardEvent) {
    if (e.key === 'Enter') e.preventDefault()
    if (!lieux.length) return
    if (e.key === 'ArrowDown') { e.preventDefault(); actif = (actif + 1) % lieux.length; ouvert = true }
    else if (e.key === 'ArrowUp') { e.preventDefault(); actif = (actif - 1 + lieux.length) % lieux.length }
    else if (e.key === 'Enter' && ouvert && actif >= 0) choisir(lieux[actif])
    else if (e.key === 'Escape' && ouvert) { e.preventDefault(); ouvert = false }
  }
</script>

<div class="voy-recherche" bind:this={racine}>
  <ChampRecherche arrondi bind:valeur={texte} {label} {placeholder} role="combobox" aria-expanded={ouvert && lieux.length > 0} aria-controls={id} aria-autocomplete="list" aria-activedescendant={ouvert && actif >= 0 ? `${id}-${actif}` : undefined} maxlength={120} oninput={() => void chercher()} onkeydown={touche} onfocus={() => void monter()} />
  {#if ouvert && lieux.length}
    <ul class="voy-lieux" role="listbox" {id} aria-label="Lieux trouvés">
      {#each lieux as l, i (i)}
        <li id="{id}-{i}" role="option" aria-selected={i === actif}><button type="button" tabindex="-1" class="voy-lieu" onmousedown={(e) => e.preventDefault()} onclick={() => choisir(l)}><strong>{l.nom}</strong>{#if l.detail}<span class="voy-lab"> · {l.detail}</span>{/if}</button></li>
      {/each}
    </ul>
  {/if}
  {#if erreur || vide}<p class="voy-lab" role="status">{erreur || vide}</p>{:else if note}<p class="voy-lab">{note}</p>{/if}
</div>
