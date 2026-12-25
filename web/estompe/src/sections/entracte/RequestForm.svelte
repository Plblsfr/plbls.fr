<script lang="ts">
  import { Attente, Icon, Alerte, Bouton } from '@plbls/ui-svelte'
  import { entracteApi } from '../../lib/api'
  import { messageOf, notify } from '../../lib/ui'
  import BoutonPrevenir from './BoutonPrevenir.svelte'
  import { entracte } from './entracte.svelte'
  import { requestableSeasons, requestBody, stateLabel, type EntracteRequest, type RequestKind, type RequestableSeries } from './entracte'

  let { kind, tmdbId, title, onclose, ondone }: { kind: RequestKind; tmdbId: number; title: string; onclose: () => void; ondone: (r: EntracteRequest) => void } = $props()

  let series = $state<RequestableSeries | null>(null)
  let chosen = $state<number[]>([])
  let busy = $state(false)
  let error = $state('')
  let panne = $state('')
  let envoyee = $state(false)
  let refus = $state(false)

  const open = $derived(series ? requestableSeasons(series) : [])
  const all = $derived(open.length > 0 && open.every((s) => chosen.includes(s.number)))

  async function lire() {
    try {
      const s = await entracteApi.series(tmdbId)
      series = s
      chosen = requestableSeasons(s).map((x) => x.number)
    } catch (e) { panne = messageOf(e, 'Impossible de lire les saisons de cette série pour le moment.') }
  }
  $effect(() => { if (kind === 'series') void lire() })
  $effect(() => { if (envoyee && entracte.push === 'on') onclose() })

  const toggleAll = () => { chosen = all ? [] : open.map((s) => s.number) }
  const toggle = (n: number) => { chosen = chosen.includes(n) ? chosen.filter((x) => x !== n) : [...chosen, n] }

  async function send() {
    busy = true
    error = ''
    try {
      const r = await entracteApi.request(requestBody(kind, tmdbId, chosen, series ?? undefined))
      notify.ok(r.joined_existing ? 'Ce titre était déjà demandé : ta demande s’y ajoute.' : 'Demande envoyée à l’administrateur.')
      ondone(r)
      if (entracte.push === 'off') envoyee = true
      else onclose()
    } catch (e) {
      error = messageOf(e, 'La demande n’a pas pu être envoyée.')
    } finally {
      busy = false
    }
  }
</script>

<form class="req" aria-label={`Demander ${title}`} onsubmit={(e) => { e.preventDefault(); void send() }}>
  {#if envoyee}
    <p class="v-note" role="status">{refus ? 'Tu suivras ta demande dans Mes demandes.' : 'Demande envoyée. Veux-tu être prévenu sur cet appareil ?'}</p>
  {:else if kind === 'movie'}
    <p class="v-note">Ce film n’est pas encore disponible. L’administrateur verra ta demande.</p>
  {:else if !series}
    <Attente erreur={panne} reessayer={lire} texte="Lecture des saisons…" />
  {:else}
    <fieldset class="req-saisons">
      <legend>Que veux-tu demander ?</legend>
      {#if open.length > 1}
        <label class="req-puce" class:on={all}><input type="checkbox" checked={all} onchange={toggleAll} /> Toutes les saisons manquantes</label>
      {/if}
      {#each series.seasons as s (s.number)}
        {@const blocked = s.complete || !!s.request_state}
        <label class="req-puce" class:on={chosen.includes(s.number)} class:off={blocked}>
          <input type="checkbox" disabled={blocked} checked={chosen.includes(s.number)} onchange={() => toggle(s.number)} />
          <span>{s.title} <span class="v-note">{s.complete ? 'disponible' : s.request_state ? stateLabel(s.request_state).toLowerCase() : `${s.available_count}/${s.episode_count}`}</span></span>
        </label>
      {/each}
    </fieldset>
    {#if !open.length}<p class="v-note">Toutes les saisons sont déjà là ou déjà demandées.</p>{/if}
  {/if}
  {#if error}<Alerte ton="danger">{error}</Alerte>{/if}
  <div class="req-actions">
    {#if envoyee}
      {#if !refus}<BoutonPrevenir texte="Oui, préviens-moi" onrefus={() => (refus = true)} />{/if}
      <Bouton variante="contour" onclick={onclose}>Fermer</Bouton>
    {:else}
      <Bouton type="submit" disabled={busy || (kind === 'series' && !chosen.length)}><Icon name="envoi" size={16} /> Envoyer la demande</Bouton>
      <Bouton variante="contour" onclick={onclose}>Annuler</Bouton>
    {/if}
  </div>
</form>

<style>
  .req { display: flex; flex-direction: column; gap: var(--espace-3); }
  .req > p { margin: 0; }
  .req-saisons { display: flex; flex-wrap: wrap; gap: var(--espace-2); margin: 0; padding: 0; border: 0; }
  .req-saisons legend { width: 100%; padding: 0 0 var(--espace-2); font-weight: 600; }
  .req-puce { display: inline-flex; align-items: center; gap: var(--espace-2); min-height: 44px; padding: 0 var(--espace-4); border-radius: var(--r-p); background: var(--papier-2); cursor: pointer; }
  .req-puce.on { background: var(--rose); font-weight: 600; }
  .req-puce.off { opacity: 0.6; cursor: default; }
  .req-puce:has(input:focus-visible) { box-shadow: var(--anneau); }
  .req-actions { display: flex; flex-wrap: wrap; gap: var(--espace-2); }
</style>
