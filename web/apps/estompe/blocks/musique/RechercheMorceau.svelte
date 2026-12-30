<script lang="ts">
  import { Bouton, ChampRecherche, Icon } from '@plbls/ui-svelte'
  import { api } from '../../lib/api'
  import { DELAI_RECHERCHE, RechercheVive } from '../../../../socle/lib/recherche.svelte'
  import type { MusicTrack } from '../../lib/types'
  import { musicLink } from '../videos/videos'
  import { clock, coverUrl } from './music'

  let { action, onchoisir, focus = false }: { action: string; onchoisir: (lien: string) => Promise<boolean>; focus?: boolean } = $props()

  const estLien = (v: string) => /^(https?:\/\/|music\.youtube\.com)/i.test(v)

  let texte = $state('')
  let envoi = $state(false)
  let champ = $state<HTMLInputElement>()
  const vive = new RechercheVive<MusicTrack>(api.musicSearch, 2)
  const lien = $derived(estLien(texte.trim()))

  $effect(() => { if (focus) champ?.focus() })

  function chercher(v: string) {
    if (estLien(v.trim())) vive.vider()
    else void vive.lancer(v)
  }

  async function choisir(adresse: string) {
    if (envoi) return
    envoi = true
    if (await onchoisir(adresse)) {
      texte = ''
      vive.vider()
    }
    envoi = false
  }

  function valider(e: Event) {
    e.preventDefault()
    const v = texte.trim()
    if (lien) void choisir(v)
    else if (v) void vive.premier(v, (m) => void choisir(musicLink(m.id)))
  }
</script>

<form class="rm" onsubmit={valider}>
  <div class="rm-champ">
    <ChampRecherche bind:valeur={texte} bind:element={champ} label="Titre, artiste ou lien" delai={DELAI_RECHERCHE} onrecherche={chercher} maxlength={2000} class="rm-saisie" />
    {#if lien}<Bouton type="submit" variante="rose" occupe={envoi}>{action}</Bouton>{/if}
  </div>
  {#if vive.erreur}
    <p class="v-note" role="alert">{vive.erreur}</p>
  {:else if vive.resultats?.length}
    <ul aria-label="Morceaux trouvés">
      {#each vive.resultats as m (m.id)}
        <li><button type="button" class="rm-morceau" disabled={envoi} onclick={() => void choisir(musicLink(m.id))} title="{action} « {m.title} »">
          <span class="rm-pochette">{#if coverUrl(m)}<img src={coverUrl(m)} alt="" loading="lazy" />{:else}<Icon name="note" size={16} />{/if}</span>
          <span class="rm-texte"><strong class="v-ell">{m.title}</strong><span class="v-ell">{m.artist}</span></span>
          {#if m.duration}<span class="v-mono v-mute">{clock(m.duration)}</span>{/if}
        </button></li>
      {/each}
    </ul>
  {:else if vive.resultats}
    <p class="v-note">Aucun morceau trouvé. Essaie un autre mot, ou colle un lien YouTube Music.</p>
  {:else if vive.enCours}
    <p class="v-note" role="status">Recherche…</p>
  {/if}
</form>

<style>
  .rm { display: grid; gap: 8px; }
  .rm p { margin: 0; }
  .rm-champ { display: flex; gap: 8px; align-items: center; }
  .rm :global(.rm-saisie) { flex: 1; }
  .rm :global(.rm-saisie .plbls-input) { height: 44px; font-size: 16px; }
  ul { display: grid; gap: 2px; max-height: min(320px, 45dvh); margin: 0; padding: 0; overflow-y: auto; list-style: none; }
  .rm-morceau { display: flex; align-items: center; gap: 12px; width: 100%; min-height: 52px; padding: 4px 8px; border: 0; border-radius: var(--r-s); background: transparent; color: var(--encre); font: inherit; font-size: 14px; text-align: left; cursor: pointer; }
  .rm-morceau:hover:not(:disabled) { background: var(--papier-2); }
  .rm-morceau:focus-visible { outline: none; box-shadow: var(--anneau-in); }
  .rm-pochette { display: grid; flex: none; place-items: center; width: 44px; height: 44px; overflow: hidden; border-radius: var(--r-xs); background: var(--papier-3); }
  .rm-pochette img { width: 100%; height: 100%; object-fit: cover; }
  .rm-texte { display: grid; flex: 1; min-width: 0; line-height: 1.3; }
  .rm-texte span { color: var(--gris); }
</style>
