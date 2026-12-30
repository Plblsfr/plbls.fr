<script lang="ts">
  import { Attente, Icon, confirmer, EtatVide, Segments, Etiquette, Bouton } from '@plbls/ui-svelte'
  import { entracteApi } from './api'
  import { Lecture } from '../../socle/lib/lecture.svelte'
  import { router } from '../../socle/lib/route.svelte'
  import { notify } from '../../socle/lib/ui'
  import ArrImport from './ArrImport.svelte'
  import ArrRaisons from './ArrRaisons.svelte'
  import { bytes, eventLabel, eventTone, queueLabel, queueTone, serviceName, since, titleLabel, type ArrBlocked, type ArrError, type ArrHistory, type ArrQueueItem, type ArrService } from './arr'

  let { queue, errors, panne = '', onreload, onsheet }: { queue: ArrQueueItem[] | null; errors: ArrError[]; panne?: string; onreload: () => unknown; onsheet: (service: ArrService, id: number) => void } = $props()

  type Vue = 'queue' | 'history' | 'blocklist'
  const vue = $derived((router.parametre('vue') || 'queue') as Vue)
  const service = $derived(router.parametre('type') as '' | ArrService)
  const lectureHistorique = new Lecture<ArrHistory[]>(async () => (await entracteApi.arrHistory()).items, 'Impossible de lire l’historique pour le moment.')
  const lectureNoire = new Lecture<ArrBlocked[]>(async () => (await entracteApi.arrBlocklist()).items, 'Impossible de lire les versions bloquées pour le moment.')
  const history = $derived(lectureHistorique.data)
  const blocked = $derived(lectureNoire.data)
  let busy = $state('')
  let importing = $state<ArrQueueItem | null>(null)

  const garde = <T extends { service: ArrService }>(l: T[] | null) => (l ?? []).filter((x) => !service || x.service === service)
  const cle = (x: { service: ArrService; id: number }) => `${x.service}:${x.id}`

  $effect(() => { if (vue === 'history') void lectureHistorique.lire(); else if (vue === 'blocklist') void lectureNoire.lire() })

  async function remove(q: ArrQueueItem, autre: boolean) {
    const nom = titleLabel(q)
    if (!(await confirmer(autre
      ? { titre: `Chercher une autre version de « ${nom} » ?`, message: `Le fichier déjà reçu est effacé, et ${serviceName(q.service)} en cherche un autre.`, action: 'Chercher une autre version', destructif: true }
      : { titre: `Supprimer « ${nom} » ?`, message: `Le fichier déjà reçu est effacé du disque. ${serviceName(q.service)} ne cherchera pas d’autre version.`, action: 'Supprimer', destructif: true }))) return
    busy = cle(q)
    try {
      await entracteApi.arrRemove(q.service, q.id, { blocklist: autre, search: autre })
      notify.ok(autre ? 'Version écartée, nouvelle recherche lancée.' : 'Téléchargement supprimé.')
    } catch (e) { notify.error(e, autre ? 'La recherche d’une autre version n’a pas pu être lancée' : 'Le téléchargement n’a pas pu être supprimé') } finally { busy = ''; onreload() }
  }

  async function unblock(b: ArrBlocked) {
    busy = cle(b)
    try { await entracteApi.arrUnblock(b.service, b.id); notify.ok('Version débloquée.') } catch (e) { notify.error(e, 'La version n’a pas pu être débloquée') } finally { busy = ''; await lectureNoire.lire() }
  }

  async function search(h: ArrHistory) {
    if (h.title_id === null) return
    try {
      await entracteApi.arrSearch(h.service, h.episode?.id ? { episodes: [h.episode.id] } : { title: h.title_id })
      notify.ok('Recherche lancée.')
    } catch (e) { notify.error(e, 'La recherche n’a pas pu être lancée') }
  }
</script>

<section class="film-section">
  <div class="film-filters">
    <h2 class="v-titre film-filters-title">Téléchargements</h2>
    <Segments class="adm-filtres" label="Vue" valeur={vue} onchange={(v) => router.regler({ vue: v === 'queue' ? '' : v })} options={[{ valeur: 'queue', label: 'En cours', compte: queue?.length || undefined }, { valeur: 'history', label: 'Historique' }, { valeur: 'blocklist', label: 'Bloquées' }]} />
    <Segments class="adm-filtres" label="Service" valeur={service} onchange={(v) => router.regler({ type: v })} options={[{ valeur: '', label: 'Tout' }, { valeur: 'radarr', label: 'Films' }, { valeur: 'sonarr', label: 'Séries' }]} />
  </div>
  {#each errors as e (e.service)}<div class="v-note adm-err" role="alert"><Icon name="alerte" size={14} /> <ArrRaisons messages={[e.message]} service={e.service} defaut="{serviceName(e.service)} ne répond pas." /></div>{/each}

  {#if vue === 'queue'}
    {#if !queue}
      <Attente erreur={panne} reessayer={onreload} texte="Lecture des téléchargements…" />
    {:else if !garde(queue).length}
      <EtatVide icone="ok">Aucun téléchargement en cours.</EtatVide>
    {:else}
      <ul class="adm-list">
        {#each garde(queue) as q (cle(q))}
          <li class="adm-item" class:adm-bloque={q.state === 'blocked'}>
            <span class="grow adm-body dl-corps">
              <strong>{titleLabel(q)}{q.episode?.title ? ` · ${q.episode.title}` : ''}</strong>
              <span class="adm-mono v-mute">{q.release}</span>
              <span class="adm-tags">
                {#if q.quality}<Etiquette ton="encre">{q.quality}</Etiquette>{/if}
                <Etiquette>{serviceName(q.service)}</Etiquette>
                <span class="v-note">{[q.indexer, q.client, bytes(q.size)].filter(Boolean).join(' · ')}</span>
              </span>
              {#if q.messages.length}<span class="v-note adm-err" role="alert"><Icon name="alerte" size={14} /> <ArrRaisons messages={q.messages} service={q.service} /></span>{/if}
            </span>
            <span class="dl-avance">
              <span class="adm-ligne dl-etat"><span class="v-tag {queueTone(q.state)}">{queueLabel(q.state)}</span><span class="adm-mono">{q.progress} %</span></span>
              <span class="adm-jauge" class:dgr={q.state === 'blocked'} class:att={q.state === 'queued' || q.state === 'paused'} role="progressbar" aria-label={`Avancement de ${titleLabel(q)}`} aria-valuemin="0" aria-valuemax="100" aria-valuenow={q.progress}><span style:width="{q.progress}%"></span></span>
              {#if q.eta && q.state === 'downloading'}<span class="v-note">fin {since(q.eta)}</span>{/if}
            </span>
            <span class="adm-actions">
              {#if q.state === 'blocked' && q.importable}<Bouton variante="contour" compact disabled={busy === cle(q)} onclick={() => (importing = q)}>Importer à la main…</Bouton>{/if}
              <Bouton variante="contour" compact disabled={busy === cle(q)} onclick={() => void remove(q, true)}>Chercher une autre version</Bouton>
              <Bouton variante="contour" compact danger disabled={busy === cle(q)} aria-label={`Supprimer ${titleLabel(q)}`} onclick={() => void remove(q, false)}>Supprimer</Bouton>
              {#if q.title_id !== null}<Bouton variante="contour" compact aria-label={`Gérer ${q.title ?? 'ce titre'}`} onclick={() => onsheet(q.service, q.title_id!)}>Gérer</Bouton>{/if}
            </span>
          </li>
        {/each}
      </ul>
    {/if}
  {:else if vue === 'history'}
    {#if !history}
      <Attente erreur={lectureHistorique.erreur} reessayer={lectureHistorique.lire} />
    {:else if !garde(history).length}
      <EtatVide icone="horloge">Aucun évènement récent.</EtatVide>
    {:else}
      <ul class="adm-list">
        {#each garde(history) as h, i (i)}
          <li class="adm-item">
            <span class="v-tag {eventTone(h.event)}">{eventLabel(h.event)}</span>
            <span class="grow adm-body dl-corps"><strong>{titleLabel(h)}</strong>{#if h.release}<span class="adm-mono v-mute">{h.release}</span>{/if}{#if h.reason}<ArrRaisons messages={[h.reason]} service={h.service} defaut="{serviceName(h.service)} a signalé un problème." class="v-note" />{/if}</span>
            <span class="v-note">{[h.quality, h.indexer, since(h.date)].filter(Boolean).join(' · ')}</span>
            {#if h.event === 'failed' && h.title_id !== null}<Bouton variante="contour" compact onclick={() => void search(h)}>Rechercher</Bouton>{/if}
          </li>
        {/each}
      </ul>
    {/if}
  {:else if !blocked}
    <Attente erreur={lectureNoire.erreur} reessayer={lectureNoire.lire} />
  {:else if !garde(blocked).length}
    <EtatVide icone="ok">Aucune version bloquée.</EtatVide>
  {:else}
    <p class="v-note">Une version bloquée n’est plus jamais téléchargée toute seule. La débloquer la rend de nouveau acceptable.</p>
    <ul class="adm-list">
      {#each garde(blocked) as b (cle(b))}
        <li class="adm-item">
          <span class="grow adm-body dl-corps"><strong>{titleLabel(b)}</strong>{#if b.release}<span class="adm-mono v-mute">{b.release}</span>{/if}{#if b.reason}<ArrRaisons messages={[b.reason]} service={b.service} class="v-note" />{/if}</span>
          <span class="v-note">{[b.quality, b.indexer, since(b.date)].filter(Boolean).join(' · ')}</span>
          <Bouton variante="contour" compact disabled={busy === cle(b)} onclick={() => void unblock(b)}>Débloquer</Bouton>
        </li>
      {/each}
    </ul>
  {/if}
</section>
{#if importing}<ArrImport item={importing} onclose={() => (importing = null)} ondone={onreload} />{/if}

<style>
  .dl-corps { flex-basis: 340px; gap: 4px; }
  .dl-avance { flex: 0 1 220px; display: flex; flex-direction: column; gap: 6px; }
  .dl-avance .adm-jauge { flex: none; width: 100%; }
  .dl-etat { justify-content: space-between; }
</style>
