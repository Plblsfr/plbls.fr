<script lang="ts">
  import { Icon, Loader, confirmer, EtatVide, Etiquette, Segments, Bouton } from '@plbls/ui-svelte'
  import { entracteApi } from './api'
  import { garderPlace } from '../../socle/lib/place.svelte'
  import { messageOf, notify } from '../../socle/lib/ui'
  import ArrRaisons from './ArrRaisons.svelte'
  import { age, bytes, filterReleases, nomLangue, phraseArr, releaseLanguages, serviceName, type ArrRelease, type ReleaseFilter, type ReleaseTarget } from './arr'

  let { target, onclose, ondone }: { target: ReleaseTarget; onclose: () => void; ondone: () => void } = $props()

  let items = $state<ArrRelease[] | null>(null)
  let error = $state('')
  let cherche = $state(false)
  let busy = $state('')
  let sent = $state<string[]>([])
  let filtre = $state<ReleaseFilter>({ approved: '', resolution: '', language: '', sort: 'score' })

  const service = $derived(serviceName(target.service))
  const visibles = $derived(filterReleases(items ?? [], filtre))
  const langues = $derived(releaseLanguages(items ?? []))
  const acceptees = $derived((items ?? []).filter((r) => r.approved).length)
  const ETATS: [ReleaseFilter['approved'], string][] = [['', 'Toutes'], ['yes', 'Acceptées'], ['no', 'Refusées']]
  const RESOLUTIONS: [string, string][] = [['', 'Toute qualité'], ['2160', '2160p'], ['1080', '1080p'], ['720', '720p']]

  let tour = 0
  async function load() {
    const moi = ++tour
    items = null
    cherche = true
    try {
      const r = await entracteApi.arrReleases(target)
      if (moi === tour) { items = r.items; error = '' }
    } catch (e) {
      if (moi === tour) error = messageOf(e, `${service} n’a pas répondu : la recherche a échoué ou a pris trop de temps.`)
    } finally { if (moi === tour) cherche = false }
  }
  $effect(() => { void target; error = ''; void load(); return () => { tour++ } })

  async function grab(r: ArrRelease) {
    if (!r.approved && !(await confirmer({ titre: 'Prendre cette version quand même ?', message: `${service} l’a refusée. ${[...new Set(r.rejections.map((m) => phraseArr(m, target.service)))].join(' ')}`, action: 'Télécharger quand même', destructif: true }))) return
    busy = r.guid
    try {
      await entracteApi.arrGrab(target.service, r)
      sent = [...sent, r.guid]
      notify.ok('Version envoyée au téléchargement.')
      ondone()
    } catch (e) {
      notify.error(e, `${service} n’a pas pu prendre cette version. Relance la recherche si elle date de plus de quelques minutes.`)
    } finally { busy = '' }
  }
</script>

<div class="film-page" use:garderPlace>
  <div class="film-filters">
    <Bouton variante="contour" compact onclick={onclose}><Icon name="gauche" size={14} /> Retour</Bouton>
    <div class="grow adm-body"><span class="v-eyebrow">Choisir une version · {service}</span><h2 class="v-titre film-filters-title">{target.label}</h2></div>
    <Bouton variante="contour" compact disabled={cherche} onclick={() => void load()}><Icon name="actualise" size={14} /> Chercher à nouveau</Bouton>
  </div>

  {#if !items}
    {#if error}
      <EtatVide icone="alerte" titre="La recherche n’a pas abouti" texte={error}>{#snippet action()}<Bouton icone="actualise" occupe={cherche} onclick={() => void load()}>Réessayer</Bouton>{/snippet}</EtatVide>
    {:else}
      <Loader text="{service} cherche partout. Compte de dix secondes à plus d’une minute." />
    {/if}
  {:else}
    {#if items.length}
      <div class="film-filters">
        <Segments class="adm-filtres" label="Décision" bind:valeur={filtre.approved} options={ETATS.map(([valeur, label]) => ({ valeur, label, compte: valeur === 'yes' ? acceptees : valeur === 'no' ? (items?.length ?? 0) - acceptees : (items?.length ?? 0) }))} />
        <Segments class="adm-filtres" label="Qualité" bind:valeur={filtre.resolution} options={RESOLUTIONS.map(([valeur, label]) => ({ valeur, label }))} />
        {#if langues.length > 1}
          <label class="adm-ligne"><span class="v-note">Langue</span>
            <select class="plbls-select" bind:value={filtre.language}><option value="">Toutes</option>{#each langues as l (l)}<option value={l}>{nomLangue(l)}</option>{/each}</select>
          </label>
        {/if}
        <label class="adm-ligne"><span class="v-note">Tri</span>
          <select class="plbls-select" bind:value={filtre.sort}><option value="score">Préférence</option><option value="seeders">Sources</option><option value="size">Taille</option><option value="age">Âge</option></select>
        </label>
      </div>
    {/if}
    {#if !visibles.length}
      <EtatVide icone="cherche">{items.length ? 'Aucune version ne passe ces filtres.' : 'Rien trouvé pour ce titre.'}</EtatVide>
    {:else}
      <ul class="adm-list">
        {#each visibles as r (r.guid)}
          <li class="adm-item" class:adm-rejetee={!r.approved}>
            <span class="grow adm-body rel-nom">
              <span class="adm-mono">{r.title}</span>
              <span class="adm-tags">
                {#if r.quality}<Etiquette ton="encre">{r.quality}</Etiquette>{/if}
                {#each r.languages as l (l)}<Etiquette>{nomLangue(l)}</Etiquette>{/each}
                {#if r.full_season}<Etiquette ton="info">Saison complète</Etiquette>{/if}
                {#each r.formats as f (f)}<Etiquette ton="rose">{f}</Etiquette>{/each}
                <span class="v-note">{[r.indexer, age(r.age)].filter(Boolean).join(' · ')}</span>
              </span>
              {#if r.rejections.length}<span class="v-note adm-att"><Icon name="alerte" size={14} /> <ArrRaisons messages={r.rejections} service={target.service} defaut="Refusée par {service}." /></span>{/if}
            </span>
            <span class="adm-col"><span class="v-eyebrow">Taille</span><span class="adm-mono">{bytes(r.size) || '?'}</span></span>
            <span class="adm-col"><span class="v-eyebrow">Sources</span><span class="adm-mono">{r.seeders === null ? r.protocol ?? '?' : `${r.seeders} / ${r.leechers ?? 0}`}</span></span>
            <span class="adm-col"><span class="v-eyebrow">Préférence</span><span class="adm-mono">{r.score > 0 ? '+' : ''}{r.score}</span></span>
            {#if sent.includes(r.guid)}
              <span class="v-tag ok"><Icon name="ok" size={12} /> Envoyée</span>
            {:else}
              <button class="plbls-button plbls-button--compact plbls-button--contour rel-action" disabled={!!busy} aria-label={`${r.approved ? 'Télécharger' : 'Prendre quand même'} ${r.title}`} onclick={() => void grab(r)}>{#if r.approved}<Icon name="telecharge" size={14} /> Télécharger{:else}Prendre quand même{/if}</button>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</div>

<style>
  .rel-nom { flex-basis: 380px; gap: 4px; }
  .rel-action { flex: 0 0 auto; min-width: 132px; }
</style>
