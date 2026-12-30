<script lang="ts">
  import { Icon } from '@plbls/ui-svelte'
  import { SvelteSet } from 'svelte/reactivity'
  import { api } from '../../lib/api'
  import type { MusicSuggestion, WatchState } from '../../lib/types'
  import { notify } from '../../../../socle/lib/ui'
  import { musicLink } from '../videos/videos'
  import { cleMorceau, melanger, rechercheDe } from './suggestions'

  let { session, onchoisir }: { session: WatchState; onchoisir: (lien: string) => Promise<boolean> } = $props()

  const titre = $props.id()
  const ecoutes = $derived(JSON.stringify([session, ...session.history.slice(-2).reverse()]
    .flatMap(({ meta }) => (meta?.artist && meta.title ? [[meta.artist, meta.title]] : []))))
  let listes = $state.raw<MusicSuggestion[][]>([])
  let cherche = $state(true)
  let envoi = $state('')
  const ajoutes = new SvelteSet<string>()
  const exclus = $derived(new Set([...ajoutes, ...[session, ...session.queue, ...session.history].flatMap(({ meta }) => (meta ? [cleMorceau(meta)] : []))]))
  const choix = $derived(melanger(listes, exclus))

  $effect(() => {
    const morceaux: [string, string][] = JSON.parse(ecoutes)
    let actuel = true
    cherche = true
    void Promise.all(morceaux.map(([artiste, nom]) => api.musicSimilar(artiste, nom).catch(() => []))).then((l) => { if (!actuel) return; listes = l; cherche = false })
    return () => { actuel = false }
  })

  async function ajouter(m: MusicSuggestion) {
    if (envoi) return
    envoi = cleMorceau(m)
    try {
      const [trouve] = await api.musicSearch(rechercheDe(m))
      if (!trouve) notify.error(null, `« ${m.title} » est introuvable sur YouTube Music.`)
      if (!trouve || await onchoisir(musicLink(trouve.id))) ajoutes.add(cleMorceau(m))
    } catch (e) {
      notify.error(e, 'Ajout impossible')
    }
    envoi = ''
  }
</script>

{#if choix.length}
  <section class="sg" aria-labelledby={titre}>
    <h3 id={titre}>Dans le même esprit</h3>
    <ul>
      {#each choix as m (cleMorceau(m))}
        <li><button type="button" disabled={!!envoi} aria-busy={envoi === cleMorceau(m)} onclick={() => void ajouter(m)} aria-label="Ajouter « {m.title} » de {m.artist}">
          <span class="sg-texte"><strong class="v-ell">{m.title}</strong><span class="v-ell">{m.artist}</span></span>
          <Icon name="plus" size={18} />
        </button></li>
      {/each}
    </ul>
  </section>
{:else if !cherche && ecoutes !== '[]'}
  <p class="sg-vide">Aucune proposition pour ce morceau.</p>
{/if}

<style>
  .sg { display: grid; gap: 4px; margin-top: 16px; }
  .sg-vide { margin: 16px 0 0; padding: 0 8px; color: var(--gris); font-size: 14px; }
  h3 { margin: 0; padding: 0 8px; color: var(--gris); font-size: 14px; font-weight: 600; }
  ul { display: grid; gap: 2px; margin: 0; padding: 0; list-style: none; }
  button { display: flex; align-items: center; gap: 12px; width: 100%; min-height: 48px; padding: 4px 8px; border: 0; border-radius: var(--r-s); background: transparent; color: var(--encre); font: inherit; font-size: 14px; text-align: left; cursor: pointer; }
  button:hover:not(:disabled) { background: var(--papier-2); }
  button:focus-visible { outline: none; box-shadow: var(--anneau-in); }
  button:disabled { cursor: default; opacity: 0.6; }
  .sg-texte { display: grid; flex: 1; min-width: 0; line-height: 1.3; }
  .sg-texte span { color: var(--gris); }
</style>
