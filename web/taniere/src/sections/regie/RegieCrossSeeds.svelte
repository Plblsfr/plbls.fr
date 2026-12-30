<script lang="ts">
  import { Alerte, Attente, Bouton, ChampRecherche, EtatVide, Icon, pluriel, Segments } from '@plbls/ui-svelte'
  import { completerEntete } from '$plbls/lib/entete.svelte'
  import { messageOf, notify } from '$plbls/lib/ui'
  import ArrRaisons from '$plbls/sections/entracte/ArrRaisons.svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import RegieCopies from './RegieCopies.svelte'
  import { Suivi } from './regie.svelte'
  import { bytes, filtrer, grouper, regieApi, torrentState, type Titre } from './regie'

  type Vue = '' | 'seul' | 'plusieurs' | 'arret'
  const suivi = new Suivi()
  $effect(() => { suivi.start(); return () => suivi.stop() })

  let outil = $state<'' | 'marche' | 'eteint' | 'absent'>('')
  $effect(() => { void regieApi.tools().then((r) => { const t = r.tools.find((x) => x.kind === 'cross-seed'); outil = !t ? 'absent' : t.enabled ? 'marche' : 'eteint' }, () => (outil = '')) })

  const vue = $derived(router.parametre('vue') as Vue)
  const q = $derived(router.parametre('q'))
  let occupe = $state('')
  let demandes = $state<Record<string, number>>({})
  let tous = $state(false)

  const titres = $derived(grouper((suivi.data?.torrents ?? []).filter((t) => t.progress >= 1 || torrentState(t.state).group === 'checking' || t.tags.includes('cross-seed'))).toSorted((a, b) => b.principal.added_at - a.principal.added_at))
  const VUES: Record<Vue, (t: Titre) => boolean> = {
    '': () => true,
    seul: (t) => t.torrents.length === 1,
    plusieurs: (t) => t.torrents.length > 1,
    arret: (t) => t.torrents.some((x) => ['error', 'stopped'].includes(torrentState(x.state).group)),
  }
  const cherches = $derived(filtrer(titres, { q }))
  const montres = $derived(cherches.filter(VUES[vue] ?? VUES['']))
  const partages = $derived(titres.filter(VUES.plusieurs).length)
  const compte = (v: Vue) => cherches.filter(VUES[v]).length

  async function chercher(t?: Titre) {
    occupe = t?.cle ?? 'tous'
    try {
      await regieApi.searchCrossSeeds(t?.principal.hash)
      if (t) { demandes[t.cle] = t.torrents.length; notify.ok(`cross-seed cherche « ${t.nom} » ailleurs.`) }
      else tous = true
    } catch (e) { notify.fail(messageOf(e, 'La recherche n’a pas pu partir.')) } finally { occupe = '' }
  }
  const note = (t: Titre) => {
    const n = t.torrents.length
    const avant = demandes[t.cle]
    return [bytes(t.size), n > 1 ? `${n} trackers` : 'un seul tracker', avant === undefined ? '' : n > avant ? 'trouvé à l’instant' : 'recherche demandée'].filter(Boolean).join(', ')
  }

  completerEntete(() => ({ detail: 'Partage sur plusieurs trackers' }))
</script>

<div class="ad-page">
  {#if outil === 'absent' || outil === 'eteint'}
    <Alerte ton="attention">{outil === 'absent' ? 'cross-seed n’est pas encore réglé.' : 'cross-seed est éteint.'} Les partages déjà en place restent visibles, mais aucune recherche ne peut partir.
      {#snippet action()}<a class="plbls-button plbls-button--compact plbls-button--contour" href={hrefs.medias('outils')}>Ouvrir les outils</a>{/snippet}
    </Alerte>
  {/if}
  {#if suivi.data?.error}<Alerte ton="danger"><ArrRaisons messages={[suivi.data.error]} service="qbittorrent" defaut="qBittorrent signale un problème." /></Alerte>{/if}

  {#if !suivi.data}
    <Attente titre="Les partages ne s’affichent pas" erreur={suivi.failed} reessayer={() => suivi.start()} texte="Lecture des partages…" />
  {:else if suivi.data.torrents}
    <div class="ad-rang">
      <h2 class="ad-phrase ad-grow rg-phrase">{pluriel(partages, 'titre')} sur {titres.length} {partages > 1 ? 'partagés' : 'partagé'} sur plusieurs trackers</h2>
      {#if outil === 'marche'}<Bouton icone="cherche" occupe={occupe === 'tous'} onclick={() => void chercher()}>Tout chercher</Bouton>{/if}
    </div>
    {#if tous}<Alerte ton="info">Recherche lancée sur tous les titres. Les nouveaux partages apparaîtront ici au fur et à mesure.</Alerte>{/if}
    <search class="ad-col">
      <ChampRecherche label="Chercher un titre" placeholder="Titre, tracker, étiquette" valeur={q} maxlength={80} oninput={(v) => router.regler({ q: v })} />
      <div class="rg-defile"><Segments label="Partages" valeur={vue} onchange={(v) => router.regler({ vue: v })} options={[{ valeur: '' as Vue, label: 'Tous', compte: compte('') }, { valeur: 'seul' as Vue, label: 'Un seul tracker', compte: compte('seul') }, { valeur: 'plusieurs' as Vue, label: 'Plusieurs', compte: compte('plusieurs') }, { valeur: 'arret' as Vue, label: 'À l’arrêt', compte: compte('arret') }]} /></div>
    </search>
    {#if montres.length}
      <ul class="ad-carte rg-titres">
        {#each montres as t (t.cle)}
          <li><div class="ad-l">
            <span class="t"><b>{t.nom}</b><small>{note(t)}</small></span>
            {#if outil === 'marche'}<Bouton variante="contour" compact occupe={occupe === t.cle} aria-label="Chercher « {t.nom} » ailleurs" onclick={() => void chercher(t)}>Chercher ailleurs</Bouton>{/if}
            <span class="rg-large"><RegieCopies torrents={t.torrents} /></span>
          </div></li>
        {/each}
      </ul>
    {:else}<EtatVide icone="copie">{titres.length ? 'Aucun titre ne correspond.' : 'Aucun téléchargement terminé dans qBittorrent.'}</EtatVide>{/if}
    {#if suivi.failed}<p class="v-note" role="status"><Icon name="alerte" size={14} /> {suivi.failed}</p>{/if}
  {/if}
</div>

<style>
  .rg-titres { margin: 0; padding: 0; list-style: none; }
  .rg-titres li { content-visibility: auto; contain-intrinsic-size: auto 110px; }
  .rg-large { flex-basis: 100%; min-width: 0; }
  .rg-defile { overflow-x: auto; scrollbar-width: none; }
  @media (max-width: 720px) { .rg-phrase { flex-basis: 100%; } }
</style>
