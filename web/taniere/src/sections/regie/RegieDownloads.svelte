<script lang="ts">
  import { Alerte, Attente, Bouton, ChampRecherche, confirmer, EtatVide, menuFrom, pluriel, Progression, Segments } from '@plbls/ui-svelte'
  import { completerEntete } from '$plbls/lib/entete.svelte'
  import { router } from '../../lib/route.svelte'
  import { notify } from '$plbls/lib/ui'
  import ArrRaisons from '$plbls/sections/entracte/ArrRaisons.svelte'
  import RegieCopies from './RegieCopies.svelte'
  import RegieLimits from './RegieLimits.svelte'
  import RegieTorrent from './RegieTorrent.svelte'
  import { Suivi } from './regie.svelte'
  import { bytes, dateCourte, disqueDe, filtrer, GENRES, groupCounts, grouper, GROUPS, isStopped, objectifTexte, OBJECTIFS, parLots, partageTexte, regieApi, resumeTorrent, speed, trackersDe, TRIS, trier, type Space, type Titre, type Torrent, type TorrentGroup } from './regie'

  const suivi = new Suivi()
  $effect(() => { suivi.start(); return () => suivi.stop() })
  let disques = $state.raw<Space[]>([])
  $effect(() => { void regieApi.spaces().then((r) => (disques = r.disks), () => {}) })

  const etat = $derived(router.parametre('etat') as TorrentGroup | '')
  const filtre = $derived({ q: router.parametre('q'), genre: router.parametre('genre'), tracker: router.parametre('tracker'), objectif: router.parametre('objectif') })
  const tri = $derived(router.parametre('tri'))
  const deplie = $derived(router.parametre('ligne'))
  let busy = $state(false)
  let opened = $state('')
  let limits = $state(false)
  let coches = $state<Record<string, boolean>>({})

  const torrents = $derived(suivi.data?.torrents ?? [])
  const titres = $derived(grouper(torrents))
  const trackers = $derived(trackersDe(torrents))
  const retenus = $derived(filtrer(titres, filtre))
  const counts = $derived(groupCounts(retenus))
  const montres = $derived(trier(etat ? retenus.filter((t) => t.groupe === etat) : retenus, tri))
  const choisis = $derived(montres.filter((t) => coches[t.cle]))
  const filtres = $derived(!!(etat || Object.values(filtre).some(Boolean)))
  const transfer = $derived(suivi.data?.transfer)
  const disque = $derived(disqueDe(disques, transfer?.free_space))
  const openedTorrent = $derived(torrents.find((t) => t.hash === opened))
  const maintenant = $derived(suivi.data ? new Date() : new Date())
  const limite = (octets: number) => (octets > 0 ? `sur ${speed(octets)}` : 'sans limite')
  const somme = (l: Titre[], champ: 'size' | 'uploaded') => bytes(l.reduce((n, t) => n + t[champ], 0)) || '0 o'
  const decimales = (n: number) => n.toLocaleString('fr-FR', { maximumFractionDigits: 2 })
  const hashes = (l: Titre[]) => l.flatMap((t) => t.torrents.map((x) => x.hash))
  const arrete = (t: Titre) => t.torrents.every(isStopped)
  const actif = (t: Titre) => t.torrents.reduce((a, b) => (b.download_speed + b.upload_speed > a.download_speed + a.upload_speed ? b : a), t.torrents.find((x) => resumeTorrent(x, maintenant).alerte) ?? t.torrents.find((x) => x.progress < 1) ?? t.principal)

  async function run(l: string[], action: (lot: string[]) => Promise<void>, echec: string) {
    busy = true
    try { await parLots(l, action); return true } catch (e) { notify.error(e, echec); return false } finally { busy = false }
  }
  const suspendre = (l: string[]) => run(l, regieApi.pause, 'La suspension n’a pas marché')
  const reprendre = (l: string[]) => run(l, regieApi.resume, 'La reprise n’a pas marché')

  async function supprimer(l: Titre[], fichiers: boolean) {
    const n = hashes(l).length
    const partages = l.length === 1 && n > 1 ? ` Il est partagé sur ${n} trackers, tous sont concernés.` : n > l.length ? ` Avec leurs partages sur d’autres trackers, ${n} torrents sont concernés.` : ''
    const ok = await confirmer({
      titre: l.length === 1 ? `Supprimer « ${l[0].nom} » ?` : `Supprimer ${l.length} téléchargements ?`,
      message: `${fichiers ? `Retiré de qBittorrent, et les fichiers sont effacés du disque (${somme(l, 'size')}).` : 'Retiré de qBittorrent. Les fichiers restent sur le disque.'}${partages}`,
      action: fichiers ? 'Supprimer avec les fichiers' : 'Supprimer',
      destructif: true,
    })
    if (ok && (await run(hashes(l), (lot) => regieApi.remove(lot, fichiers), 'La suppression n’a pas marché'))) coches = {}
  }
  const menuSupprimer = (el: HTMLElement, l: Titre[]) => menuFrom(el, [
    { label: 'Supprimer, garder les fichiers', danger: true, run: () => void supprimer(l, false) },
    { label: 'Supprimer avec les fichiers', danger: true, run: () => void supprimer(l, true) },
  ])
  async function retirerCopie(t: Torrent) {
    const ou = t.tracker ?? 'ce tracker'
    if (await confirmer({ titre: `Ne plus partager sur ${ou} ?`, message: 'Ce partage est retiré de qBittorrent. Les fichiers et les autres trackers ne bougent pas.', action: 'Retirer', destructif: true })) await run([t.hash], (lot) => regieApi.remove(lot, false), 'Le partage n’a pas pu être retiré')
  }
  const menuCopie = (el: HTMLElement, t: Torrent) => menuFrom(el, [
    { label: 'Fichiers et réglages', run: () => (opened = t.hash) },
    isStopped(t) ? { label: 'Reprendre ce partage', run: () => void reprendre([t.hash]) } : { label: 'Suspendre ce partage', run: () => void suspendre([t.hash]) },
    { label: 'Retirer de ce tracker', danger: true, run: () => void retirerCopie(t) },
  ])
  const toutCocher = (oui: boolean) => (coches = oui ? Object.fromEntries(montres.map((t) => [t.cle, true])) : {})
  const effacer = () => router.regler({ etat: '', q: '', genre: '', tracker: '', objectif: '' })

  completerEntete(() => ({ detail: 'Suivi en direct de qBittorrent' }))
</script>

{#snippet info(nom: string, valeur: string)}<div><dt>{nom}</dt><dd>{valeur}</dd></div>{/snippet}

{#snippet menu(nom: string, cle: string, valeur: string, tous: string, options: { id: string; label: string }[])}
  <label class="plbls-field rg-menu"><span>{nom}</span>
    <select class="plbls-select" value={valeur} onchange={(e) => router.regler({ [cle]: e.currentTarget.value })}>
      {#if tous}<option value="">{tous}</option>{/if}
      {#each options as o (o.id)}<option value={o.id}>{o.label}</option>{/each}
    </select>
  </label>
{/snippet}

<div class="ad-page">
  {#if transfer}
    <dl class="ad-carte pad rg-debits" aria-label="Session qBittorrent">
      <div><dt>Réception</dt><dd>{speed(transfer.download_speed)}<small>{limite(transfer.download_limit)}</small></dd></div>
      <div><dt>Envoi</dt><dd>{speed(transfer.upload_speed)}<small>{limite(transfer.upload_limit)}</small></dd></div>
      {#if disque}<div><dt>Disque</dt><dd>{bytes(disque.total - disque.free)} pris<small>{bytes(disque.free)} libres</small></dd></div>
      {:else if transfer.free_space !== null}<div><dt>Disque</dt><dd>{bytes(transfer.free_space)}<small>libres</small></dd></div>{/if}
      {#if transfer.connection !== 'connected'}<div><dt>Connexion</dt><dd>{transfer.connection === 'firewalled' ? 'Pare-feu' : 'Coupée'}<small>{transfer.connection === 'firewalled' ? 'port fermé' : 'aucun échange'}</small></dd></div>{/if}
      <div class="rg-bout"><Bouton variante="contour" compact icone="curseurs" onclick={() => (limits = true)}>{transfer.alternative ? 'Limites réduites' : 'Limites'}</Bouton></div>
    </dl>
  {/if}

  {#if suivi.data && (suivi.data.error || suivi.failed)}
    <Alerte ton="danger">{#if suivi.data.error}<ArrRaisons messages={[suivi.data.error]} service="qbittorrent" defaut="qBittorrent signale un problème." />{:else}Le suivi ne répond plus. Ce qui suit date de la dernière lecture, nouvel essai dans quelques secondes.{/if}</Alerte>
  {/if}

  {#if !suivi.data}
    <Attente titre="Les téléchargements ne s’affichent pas" erreur={suivi.failed} reessayer={() => suivi.start()} texte="Lecture des téléchargements…" />
  {:else if suivi.data.torrents}
    <search class="ad-col">
      <ChampRecherche label="Chercher un téléchargement" placeholder="Titre, fichier, étiquette" valeur={filtre.q} maxlength={80} oninput={(v) => router.regler({ q: v })} />
      <div class="rg-defile"><Segments label="État" valeur={etat} onchange={(v) => router.regler({ etat: v })} options={[{ valeur: '' as const, label: 'Tous', compte: retenus.length }, ...GROUPS.filter((g) => counts[g.id] || etat === g.id).map((g) => ({ valeur: g.id, label: g.label, compte: counts[g.id] }))]} /></div>
      <div class="rg-menus">
        {@render menu('Type', 'genre', filtre.genre, 'Tous', GENRES.map((g) => ({ id: g.id, label: g.pluriel })))}
        {@render menu('Tracker', 'tracker', filtre.tracker, 'Tous', trackers.map((t) => ({ id: t, label: t })))}
        {@render menu('Objectif de partage', 'objectif', filtre.objectif, 'Peu importe', OBJECTIFS)}
        {@render menu('Trier par', 'tri', tri, '', TRIS)}
      </div>
    </search>

    {#if !montres.length}
      <EtatVide icone="telecharge">{titres.length ? 'Aucun téléchargement ne correspond.' : 'Aucun téléchargement dans qBittorrent.'}{#snippet action()}{#if filtres}<Bouton variante="contour" compact onclick={effacer}>Effacer les filtres</Bouton>{/if}{/snippet}</EtatVide>
    {:else}
      <div class="ad-rang rg-bilan">
        <label class="rg-case"><input type="checkbox" checked={choisis.length === montres.length} indeterminate={choisis.length > 0 && choisis.length < montres.length} onchange={(e) => toutCocher(e.currentTarget.checked)} />Tout choisir</label>
        <span class="ad-grow ad-doux">{pluriel(montres.length, 'affiché')}, {somme(montres, 'size')} sur le disque, {somme(montres, 'uploaded')} envoyés</span>
        {#if filtres}<Bouton variante="lien" compact onclick={effacer}>Effacer les filtres</Bouton>{/if}
      </div>
      {#if choisis.length}
        <div class="rg-lot" role="group" aria-label="Actions sur la sélection">
          <b class="ad-grow" role="status">{pluriel(choisis.length, 'choisi')}, {somme(choisis, 'size')}</b>
          <Bouton variante="contour" compact disabled={busy} onclick={() => void suspendre(hashes(choisis))}>Suspendre</Bouton>
          <Bouton variante="contour" compact disabled={busy} onclick={() => void reprendre(hashes(choisis))}>Reprendre</Bouton>
          <Bouton variante="contour" compact danger disabled={busy} aria-haspopup="menu" onclick={(e) => menuSupprimer(e.currentTarget, choisis)}>Supprimer…</Bouton>
        </div>
      {/if}
      <ul class="ad-carte rg-liste">
        {#each montres as t (t.cle)}
          {@const x = actif(t)}
          {@const resume = resumeTorrent(x, maintenant)}
          {@const ouvert = t.torrents.some((y) => y.hash === deplie)}
          <li class="rg-item">
            <input type="checkbox" aria-label="Choisir {t.nom}" checked={!!coches[t.cle]} onchange={(e) => (coches[t.cle] = e.currentTarget.checked)} />
            <div class="rg-corps">
              <button type="button" class="rg-ligne" aria-expanded={ouvert} aria-controls="rg-{t.cle}" onclick={() => router.regler({ ligne: ouvert ? '' : t.cle })}>
                <span class="rg-nom"><b>{t.nom}</b><small>{GENRES.find((g) => g.id === t.genre)?.label}</small></span>
                <span class="rg-etat {resume.alerte ? 'dgr' : t.groupe === 'seeding' ? 'ok' : ''}">{resume.texte}</span>
              </button>
              {#if x.progress < 1}<Progression label="Avancement" valeur={x.progress * 100} ton={resume.alerte ? 'danger' : 'encre'} />{/if}
              <dl class="rg-infos">
                {@render info('Taille', bytes(t.size) || '?')}
                {@render info('Ratio', decimales(t.ratio))}
                {@render info('Envoyé', bytes(t.uploaded) || '0 o')}
                {@render info('Partagé', partageTexte({ ...t.principal, seeding_time_limit: null }))}
                {@render info(t.trackers.length > 1 ? 'Trackers' : 'Tracker', t.trackers.join(', ') || 'aucun joignable')}
              </dl>
              {#if ouvert}
                <div class="rg-plus" id="rg-{t.cle}">
                  {#if t.sub}<p class="v-note rg-sub">{t.sub}</p>{/if}
                  <dl class="rg-infos">
                    {@render info('Objectif', objectifTexte(t.principal) ? `${objectifTexte(t.principal)}, ${t.objectif === 'atteint' ? 'atteint' : 'pas encore'}` : 'aucun')}
                    {@render info('Sources', `${x.seeds} sur ${x.swarm_seeds ?? '?'}`)}
                    {@render info('Clients', `${x.peers} sur ${x.swarm_peers ?? '?'}`)}
                    {@render info('Débits', `↓ ${speed(x.download_speed)} · ↑ ${speed(x.upload_speed)}`)}
                    {@render info('Ajouté le', dateCourte(t.principal.added_at))}
                    {#if t.principal.completed_at}{@render info('Fini le', dateCourte(t.principal.completed_at))}{/if}
                    {@render info('Catégorie', t.principal.category || 'aucune')}
                    {#if t.principal.tags.length}{@render info('Étiquettes', t.principal.tags.join(', '))}{/if}
                    {#if x.availability !== null && x.availability !== undefined}{@render info('Disponibilité', decimales(x.availability))}{/if}
                  </dl>
                  <RegieCopies torrents={t.torrents} onchoisir={menuCopie} />
                  <div class="ad-rang">
                    {#if arrete(t)}<Bouton variante="contour" compact icone="lecture" disabled={busy} onclick={() => void reprendre(hashes([t]))}>Reprendre</Bouton>
                    {:else}<Bouton variante="contour" compact icone="pause" disabled={busy} onclick={() => void suspendre(hashes([t]))}>Suspendre</Bouton>{/if}
                    <Bouton variante="contour" compact disabled={busy} onclick={() => void run(hashes([t]), regieApi.recheck, 'La vérification n’a pas pu être lancée')}>Revérifier</Bouton>
                    <Bouton variante="contour" compact onclick={() => (opened = t.principal.hash)}>Fichiers et réglages</Bouton>
                    <span class="ad-grow"></span>
                    <Bouton variante="contour" compact danger disabled={busy} aria-haspopup="menu" onclick={(e) => menuSupprimer(e.currentTarget, [t])}>Supprimer…</Bouton>
                  </div>
                </div>
              {/if}
            </div>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</div>
{#if openedTorrent}<RegieTorrent torrent={openedTorrent} categories={suivi.data?.categories ?? []} onclose={() => (opened = '')} />{/if}
{#if limits && transfer}<RegieLimits {transfer} onclose={() => (limits = false)} />{/if}

<style>
  dl, dd, p, ul { margin: 0; }
  .rg-debits { display: flex; flex-wrap: wrap; gap: 10px 28px; }
  .rg-debits dt, .rg-infos dt { color: var(--gris); font-size: 14px; }
  .rg-debits dd { font-size: 17px; font-weight: 700; font-variant-numeric: tabular-nums; }
  .rg-debits small { display: block; color: var(--gris); font-size: 14px; font-weight: 400; }
  .rg-bout { align-self: center; margin-left: auto; }
  .rg-defile { overflow-x: auto; scrollbar-width: none; }
  .rg-menus { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 12px; }
  .rg-menu, .rg-menu select { width: 100%; min-width: 0; }
  .rg-bilan { padding-left: 18px; }
  .rg-case { display: inline-flex; align-items: center; gap: 10px; min-height: max(32px, var(--cible)); font-size: 14px; cursor: pointer; }
  .rg-lot { position: sticky; top: 8px; z-index: 2; display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 12px 18px; border-radius: var(--r-l); background: var(--rose-doux); }
  .rg-liste { padding: 0; list-style: none; }
  .rg-item { display: grid; grid-template-columns: auto minmax(0, 1fr); gap: 14px; padding: 12px 18px; border-top: 1px solid var(--trait); content-visibility: auto; contain-intrinsic-size: auto 125px; }
  .rg-item:first-child { border-top: 0; }
  .rg-item > input { margin-top: 13px; }
  .rg-corps { display: flex; flex-direction: column; gap: 10px; min-width: 0; }
  .rg-ligne { display: flex; align-items: center; gap: 14px; min-height: 44px; padding: 0; border: 0; border-radius: var(--r-s); background: none; color: inherit; font: inherit; text-align: left; cursor: pointer; }
  .rg-ligne:focus-visible { outline: none; box-shadow: var(--anneau); }
  .rg-nom { display: flex; flex: 1; flex-direction: column; min-width: 0; overflow-wrap: anywhere; }
  .rg-nom b { font-weight: 600; }
  .rg-nom small { color: var(--gris); font-size: 14px; }
  .rg-etat { color: var(--gris); font-size: 14px; font-weight: 600; text-align: right; font-variant-numeric: tabular-nums; }
  .rg-etat.ok { color: var(--ok); }
  .rg-etat.dgr { color: var(--danger); }
  .rg-infos { display: grid; grid-template-columns: repeat(4, minmax(0, 130px)) minmax(0, 1fr); gap: 8px 28px; font-size: 14px; }
  .rg-infos dd { font-weight: 600; overflow-wrap: anywhere; font-variant-numeric: tabular-nums; }
  .rg-plus { display: flex; flex-direction: column; gap: 14px; padding: 14px; border-radius: var(--r); background: var(--papier-2); }
  .rg-plus .rg-infos { grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); }
  .rg-sub { overflow-wrap: anywhere; }
  @media (max-width: 720px) {
    .rg-menus { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    .rg-item { gap: 12px; padding: 12px 14px; }
    .rg-bilan { padding-left: 14px; }
    .rg-infos { display: flex; flex-wrap: wrap; gap: 8px 20px; }
    .rg-etat { max-width: 45%; }
    .rg-lot b { flex-basis: 100%; }
  }
</style>
