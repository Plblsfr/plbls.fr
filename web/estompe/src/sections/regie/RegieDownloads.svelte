<script lang="ts">
  import { Icon, confirmer, menuFrom, EtatVide, Attente } from '@plbls/ui-svelte'
  import { completerEntete } from '../../lib/entete.svelte'
  import { garderPlace } from '../../lib/place.svelte'
  import { router } from '../../lib/route.svelte'
  import { notify } from '../../lib/ui'
  import RegieLimits from './RegieLimits.svelte'
  import RegieTorrent from './RegieTorrent.svelte'
  import { Suivi } from './regie.svelte'
  import { GROUPS, avancementPartage, bytes, connexionTexte, dateCourte, filterTorrents, groupCounts, isStopped, objectifTexte, partageTexte, ratioTexte, regieApi, resumeTorrent, speed, torrentLabel, torrentState, type Torrent, type TorrentGroup } from './regie'

  const suivi = new Suivi()
  $effect(() => { suivi.start(); return () => suivi.stop() })

  const group = $derived(router.parametre('etat') as TorrentGroup | '')
  const query = $derived(router.parametre('q'))
  let busy = $state('')
  let deplie = $state('')
  let opened = $state('')
  let limits = $state(false)

  const all = $derived(suivi.data?.torrents ?? [])
  const counts = $derived(groupCounts(all))
  const shown = $derived(filterTorrents(all, group, query))
  const transfer = $derived(suivi.data?.transfer)
  const openedTorrent = $derived(all.find((t) => t.hash === opened))
  const maintenant = $derived(suivi.data ? new Date() : new Date())
  const limite = (octets: number) => (octets > 0 ? `/ ${speed(octets)}` : 'sans limite')

  async function run(t: Torrent, action: () => Promise<void>, echec: string) {
    busy = t.hash
    try { await action() } catch (e) { notify.error(e, echec) } finally { busy = '' }
  }
  async function remove(t: Torrent, files: boolean) {
    const ok = await confirmer({
      titre: `Supprimer « ${torrentLabel(t).title} » ?`,
      message: files ? 'Le torrent est retiré de qBittorrent et ses fichiers sont effacés du disque.' : 'Le torrent est retiré de qBittorrent. Ses fichiers restent sur le disque.',
      action: files ? 'Supprimer avec les fichiers' : 'Supprimer',
      destructif: true,
    })
    if (ok) await run(t, () => regieApi.remove([t.hash], files), 'Le torrent n’a pas pu être supprimé')
  }
  function menuSupprimer(el: HTMLElement, t: Torrent) {
    menuFrom(el, [
      { label: 'Supprimer, garder les fichiers', danger: true, run: () => void remove(t, false) },
      { label: 'Supprimer avec les fichiers', danger: true, run: () => void remove(t, true) },
    ])
  }
  const basculer = (t: Torrent) => (deplie = deplie === t.hash ? '' : t.hash)
  function barre(t: Torrent): { valeur: number; partage: boolean } {
    const g = torrentState(t.state).group
    if (t.progress < 1 || g === 'error' || g === 'checking') return { valeur: Math.min(t.progress, 1), partage: false }
    return { valeur: avancementPartage(t), partage: true }
  }

  completerEntete(() => ({ recherche: { label: 'Filtrer les téléchargements', placeholder: 'Titre, tracker, catégorie', maxlength: 80, valeur: query, oninput: (v) => router.regler({ q: v }) } }))
</script>

<div class="film-page" use:garderPlace>
  {#if transfer}
    <dl class="rg-bandeau" aria-label="Session qBittorrent">
      <div><dt>Réception</dt><dd>{speed(transfer.download_speed)} <small>{limite(transfer.download_limit)}</small></dd></div>
      <div><dt>Envoi</dt><dd>{speed(transfer.upload_speed)} <small>{limite(transfer.upload_limit)}</small></dd></div>
      <div><dt>Limites</dt><dd>{transfer.alternative ? 'alternatives' : 'normales'} <button class="rg-lien" onclick={() => (limits = true)}>modifier</button></dd></div>
      <div><dt>Connexion</dt><dd>{connexionTexte(transfer.connection)}</dd></div>
      {#if transfer.peers !== undefined}<div><dt>Pairs</dt><dd>{transfer.peers} <small>· {transfer.dht_nodes ?? 0} nœuds DHT</small></dd></div>{/if}
      {#if transfer.free_space !== null}<div><dt>Disque</dt><dd>{bytes(transfer.free_space)} <small>libres</small></dd></div>{/if}
    </dl>
  {/if}

  {#if suivi.data && (suivi.data.error || suivi.failed)}
    <p class="v-well v-note rg-err" role="alert"><Icon name="alerte" size={14} /> {suivi.data.error ? `qBittorrent : ${suivi.data.error}` : 'La Régie ne répond pas. Ce qui suit date de la dernière lecture, et l’app réessaie toute seule.'}</p>
  {/if}

  {#if !suivi.data}
    <Attente titre="Les téléchargements ne s’affichent pas" erreur={suivi.failed} reessayer={() => suivi.start()} texte="Lecture des téléchargements…" />
  {:else if suivi.data.torrents}
    <div class="film-filters">
      <div class="rg-filtres" role="group" aria-label="État">
        <button aria-pressed={group === ''} onclick={() => router.regler({ etat: '' })}>Tous <span>{all.length}</span></button>
        {#each GROUPS.filter((g) => counts[g.id] || group === g.id) as g (g.id)}
          <button aria-pressed={group === g.id} onclick={() => router.regler({ etat: g.id })}>{g.label} <span>{counts[g.id]}</span></button>
        {/each}
      </div>
    </div>

    {#if !shown.length}
      <EtatVide icone="ok">{all.length ? 'Aucun téléchargement ne correspond.' : 'Aucun téléchargement dans qBittorrent.'}</EtatVide>
    {:else}
      <ul class="rg-list">
        {#each shown as t (t.hash)}
          {@const nom = torrentLabel(t)}
          {@const resume = resumeTorrent(t, maintenant)}
          {@const b = barre(t)}
          {@const ouvert = deplie === t.hash}
          <li class="rg-item" class:ouvert>
            <button class="rg-ligne" onclick={() => basculer(t)} aria-expanded={ouvert} aria-controls="rg-{t.hash}">
              <span class="rg-l1"><strong class="rg-nom">{nom.title}</strong><span class="rg-etat" class:alerte={resume.alerte}>{resume.texte}</span></span>
              <span class="rg-barre" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.floor(b.valeur * 100)} aria-label={b.partage ? 'Objectif de partage' : 'Progression'}><span class:partage={b.partage} class:alerte={resume.alerte} style:width="{b.valeur * 100}%"></span></span>
              <span class="rg-meta">
                <span class:alerte={resume.alerte}>{t.tracker ?? 'aucun tracker joignable'}</span>
                <span>ratio <b>{ratioTexte(t)}</b></span>
                <span>partage <b>{partageTexte(t)}</b></span>
              </span>
              <span class="rg-chevron" aria-hidden="true"><Icon name="bas" size={18} /></span>
            </button>
            {#if ouvert}
              <div class="rg-detail" id="rg-{t.hash}">
                {#if nom.sub}<p class="v-note rg-sub">{nom.sub}</p>{/if}
                <div class="rg-groupes">
                  <div><h3>Avancement</h3><p>{bytes(t.downloaded ?? t.progress * t.size) || '0 o'} reçus sur {bytes(t.size)}</p><p>↓ {speed(t.download_speed)} · ↑ {speed(t.upload_speed)}</p></div>
                  <div><h3>Partage</h3><p>{bytes(t.uploaded ?? 0) || '0 o'} envoyés</p><p>{objectifTexte(t) ? `Objectif : ${objectifTexte(t)}` : 'Aucun objectif de partage'}</p></div>
                  <div><h3>Essaim</h3><p>{t.seeds} sources sur {t.swarm_seeds ?? '?'} · {t.peers} clients sur {t.swarm_peers ?? '?'}</p><p>{t.availability !== null && t.availability !== undefined ? `Disponibilité ${t.availability.toLocaleString('fr-FR', { maximumFractionDigits: 2 })}` : 'Disponibilité inconnue'}</p></div>
                  <div><h3>Torrent</h3><p>{t.category || 'Sans catégorie'}{t.tags.length ? ` · ${t.tags.join(', ')}` : ''}</p><p>Ajouté le {dateCourte(t.added_at)}{t.completed_at ? ` · fini le ${dateCourte(t.completed_at)}` : ''}</p></div>
                </div>
                <div class="rg-actions">
                  {#if isStopped(t)}
                    <button class="plbls-button plbls-button--compact plbls-button--contour" disabled={busy === t.hash} onclick={() => void run(t, () => regieApi.resume([t.hash]), 'Le torrent n’a pas pu être repris')}><Icon name="lecture" size={14} /> Reprendre</button>
                  {:else}
                    <button class="plbls-button plbls-button--compact plbls-button--contour" disabled={busy === t.hash} onclick={() => void run(t, () => regieApi.pause([t.hash]), 'Le torrent n’a pas pu être suspendu')}><Icon name="pause" size={14} /> Suspendre</button>
                  {/if}
                  <button class="plbls-button plbls-button--compact plbls-button--contour" disabled={busy === t.hash} onclick={() => void run(t, () => regieApi.recheck([t.hash]), 'La vérification n’a pas pu être lancée')}>Revérifier</button>
                  <button class="plbls-button plbls-button--compact plbls-button--contour" onclick={() => (opened = t.hash)}>Fichiers et réglages</button>
                  <span class="grow"></span>
                  <button class="plbls-button plbls-button--compact plbls-button--discret plbls-button--danger" disabled={busy === t.hash} onclick={(e) => menuSupprimer(e.currentTarget, t)} aria-haspopup="menu">Supprimer…</button>
                </div>
              </div>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</div>
{#if openedTorrent}<RegieTorrent torrent={openedTorrent} categories={suivi.data?.categories ?? []} onclose={() => (opened = '')} />{/if}
{#if limits && transfer}<RegieLimits {transfer} onclose={() => (limits = false)} />{/if}

<style>
  .rg-bandeau { display: flex; flex-wrap: wrap; gap: var(--espace-3) var(--espace-6); margin: 0 0 var(--espace-4); padding: var(--espace-3) var(--espace-4); border-radius: var(--r); background: var(--surface); box-shadow: var(--o1); }
  .rg-bandeau div { display: flex; flex-direction: column; min-width: 0; }
  .rg-bandeau dt { font-size: 12px; color: var(--gris); }
  .rg-bandeau dd { margin: 0; font-weight: 600; font-variant-numeric: tabular-nums; }
  .rg-bandeau small { font-size: 12px; font-weight: 400; color: var(--gris); }
  .rg-lien { min-height: var(--cible); padding: 0; border: 0; background: none; color: var(--gris); font: inherit; font-size: 12px; font-weight: 400; text-decoration: underline; text-underline-offset: 3px; cursor: pointer; }
  .rg-lien:hover { color: var(--encre); }
  .rg-filtres { display: flex; flex-wrap: wrap; gap: var(--espace-4); }
  .rg-filtres button { min-height: max(36px, var(--cible)); padding: 0 2px; border: 0; border-bottom: 2px solid transparent; background: none; color: var(--gris); font: inherit; font-size: 14px; cursor: pointer; }
  .rg-filtres button[aria-pressed='true'] { color: var(--encre); border-bottom-color: var(--rose-fonce); }
  .rg-filtres span { font-variant-numeric: tabular-nums; opacity: 0.7; }
  .rg-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .rg-item { box-shadow: inset 0 -1px 0 var(--trait); }
  .rg-item.ouvert { margin: var(--espace-2) calc(-1 * var(--espace-3)); padding: 0 var(--espace-3) var(--espace-4); border-radius: var(--r); background: var(--surface); box-shadow: var(--o1); }
  .rg-ligne { display: grid; grid-template-columns: minmax(0, 1fr) auto; column-gap: var(--espace-3); width: 100%; padding: var(--espace-3) 0; border: 0; background: none; color: inherit; font: inherit; text-align: left; cursor: pointer; }
  .rg-ligne:focus-visible { outline: none; box-shadow: var(--anneau-in); border-radius: var(--r-s); }
  .rg-ligne > :not(.rg-chevron) { grid-column: 1; }
  .rg-chevron { grid-column: 2; grid-row: 1 / span 3; align-self: center; display: grid; color: var(--gris); transition: transform var(--d) var(--sortie); }
  .ouvert .rg-chevron { transform: rotate(180deg); }
  .rg-l1 { display: flex; align-items: baseline; gap: var(--espace-3); min-width: 0; }
  .rg-nom { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .rg-etat { flex: none; font-size: 13px; font-variant-numeric: tabular-nums; }
  .rg-barre { display: block; height: 4px; margin: 8px 0 6px; border-radius: 2px; background: var(--papier-3); overflow: hidden; }
  .rg-barre > span { display: block; height: 100%; border-radius: 2px; background: var(--encre); }
  .rg-barre > span.partage { background: var(--gris); }
  .rg-barre > span.alerte { background: var(--danger); }
  .rg-meta { display: flex; flex-wrap: wrap; gap: 2px var(--espace-4); font-size: 13px; color: var(--gris); font-variant-numeric: tabular-nums; }
  .rg-meta b { font-weight: 500; color: var(--encre); }
  .alerte { color: var(--danger); }
  .rg-detail { display: flex; flex-direction: column; gap: var(--espace-3); padding-top: var(--espace-3); box-shadow: inset 0 1px 0 var(--trait); }
  .rg-sub { margin: 0; overflow-wrap: anywhere; }
  .rg-groupes { display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: var(--espace-4); }
  .rg-groupes h3 { margin: 0 0 4px; font-family: inherit; font-size: 12px; font-weight: 500; letter-spacing: 0.04em; text-transform: uppercase; color: var(--gris); }
  .rg-groupes p { margin: 0; font-size: 14px; font-variant-numeric: tabular-nums; }
  .rg-actions { display: flex; flex-wrap: wrap; align-items: center; gap: var(--espace-2); }
  .rg-err { display: flex; align-items: center; gap: 6px; margin: 0; color: var(--danger); }
</style>
