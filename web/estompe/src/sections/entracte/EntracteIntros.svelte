<script lang="ts">
  import Icon from '../../components/Icon.svelte'
  import Loader from '../../components/Loader.svelte'
  import { entracteApi } from '../../lib/api'
  import { confirmer } from '../../lib/confirm.svelte'
  import { notify } from '../../lib/ui'
  import { introAnalysed, introCoverage, introLabel, introPending, introTone, outroShare, type IntroAdmin, type IntroDetail, type IntroSeason, type IntroSeries } from './entracte'
  import { clock } from './films'

  let intros = $state<IntroAdmin | null>(null)
  let busy = $state('')
  let open = $state<string | null>(null)
  let details = $state<Record<string, IntroDetail>>({})

  const date = (s: string) => new Date(s).toLocaleString('fr-FR', { dateStyle: 'medium', timeStyle: 'short' })
  const key = (s: IntroSeries, x: IntroSeason) => `${s.id}:${x.number}`
  const plage = (debut: number, fin: number) => `${clock(debut)} → ${clock(fin)}`

  async function load() {
    try { intros = await entracteApi.intros() } catch (e) { notify.error(e, 'Les intros sont indisponibles') }
  }
  $effect(() => { void load() })
  $effect(() => {
    if (!intros?.items.some(introPending)) return
    const minuteur = setInterval(() => { if (!document.hidden) void load() }, 10_000)
    return () => clearInterval(minuteur)
  })

  async function loadDetail(id: string) {
    try { details = { ...details, [id]: await entracteApi.introDetail(id) } } catch (e) { notify.error(e, 'Le détail est indisponible') }
  }

  async function toggle(s: IntroSeries, x: IntroSeason) {
    const k = key(s, x)
    open = open === k ? null : k
    if (open === k) await loadDetail(s.id)
  }

  async function setMode(auto: boolean) {
    busy = 'mode'
    try {
      await entracteApi.introMode(auto ? 'automatique' : 'manuel')
      notify.ok(auto ? 'Détection automatique activée.' : 'Détection manuelle : rien ne démarre seul.')
    } catch (e) { notify.error(e, 'Le mode n’a pas pu être changé') } finally { busy = ''; await load() }
  }

  async function analyse(s: IntroSeries, x?: IntroSeason) {
    busy = x ? key(s, x) : s.id
    try {
      const r = await entracteApi.introAnalyze(s.id, x?.number)
      const quoi = x ? `« ${s.title} », saison ${x.number}` : `« ${s.title} »`
      notify.ok(r.queued ? `${quoi} : ${r.queued} saison${r.queued > 1 ? 's' : ''} en file.` : `${quoi} est déjà en file.`)
    } catch (e) { notify.error(e, 'L’analyse n’a pas pu être lancée') } finally {
      busy = ''
      details = Object.fromEntries(Object.entries(details).filter(([id]) => id !== s.id))
      await load()
    }
  }

  async function clear(s: IntroSeries) {
    if (!(await confirmer({ titre: `Effacer les intros de « ${s.title} »`, message: 'Le bouton « Passer l’intro » disparaît pour cette série jusqu’à la prochaine analyse, et « Épisode suivant » n’apparaît plus que dans les deux dernières minutes.', action: 'Effacer', destructif: true }))) return
    busy = s.id
    try { await entracteApi.introClear(s.id); notify.ok('Intros effacées.') } catch (e) { notify.error(e, 'Les intros n’ont pas pu être effacées') } finally {
      busy = ''
      open = null
      await load()
    }
  }
</script>

{#if !intros}
  <Loader />
{:else}
  <section class="film-section">
    <div class="film-section-head"><h2 class="v-titre">Intro et générique de fin</h2><button class="plbls-button plbls-button--compact plbls-button--contour" onclick={() => void load()}><Icon name="actualise" size={14} /> Actualiser</button></div>
    <label class="adm-switch">
      <input type="checkbox" role="switch" checked={intros.mode === 'automatique'} disabled={busy === 'mode'} onchange={(e) => void setMode(e.currentTarget.checked)} />
      <span><span class="v-lbl">Détection automatique</span><span class="v-note">Après chaque synchronisation, les saisons jamais analysées sont mises en file : intro et générique de fin sont cherchés ensemble. Désactivée : l’analyse se lance série par série ou saison par saison, ci-dessous.</span></span>
    </label>
    {#if !intros.available}<p class="v-note adm-err" role="alert"><Icon name="alerte" size={14} /> Chromaprint est indisponible sur le serveur (ni ffmpeg, ni fpcalc) : aucune analyse ne peut aboutir.</p>{/if}
  </section>
  {#if !intros.items.length}
    <div class="v-empty"><Icon name="film" size={28} /><p class="v-note">Aucune série dans la bibliothèque.</p></div>
  {:else}
    <ul class="adm-list">
      {#each intros.items as s (s.id)}
        <li class="adm-intro">
          <div class="adm-intro-tete">
            <strong class="grow truncate">{s.title}{s.year ? ` (${s.year})` : ''}</strong>
            <button class="plbls-button plbls-button--compact" disabled={busy === s.id || introPending(s)} onclick={() => void analyse(s)}>{introAnalysed(s) ? 'Tout réanalyser' : 'Analyser'}</button>
            {#if introAnalysed(s)}
              <button class="plbls-button plbls-button--compact plbls-button--contour plbls-button--danger" disabled={busy === s.id} aria-label={`Effacer les intros de ${s.title}`} onclick={() => void clear(s)}>Effacer</button>
            {/if}
          </div>
          <ul class="adm-saisons">
            {#each s.seasons as x (x.number)}
              {@const k = key(s, x)}
              {@const d = details[s.id]?.seasons.find((y) => y.number === x.number)}
              <li class="adm-saison">
                <div class="adm-saison-ligne">
                  <span class="adm-saison-nom"><span class="v-lbl">Saison {x.number}</span><span class="v-note">{x.episodes} épisode{x.episodes > 1 ? 's' : ''}{x.updated_at && x.state !== 'jamais' ? ` · ${date(x.updated_at)}` : ''}</span></span>
                  <span class="adm-saison-etat">
                    {#if x.state === 'trouvee'}
                      {#each introCoverage(x) as c (c.label)}
                        <span class="adm-couverture {c.tone}" title={`${c.label} trouvé dans ${c.n} épisode${c.n > 1 ? 's' : ''} sur ${x.episodes}`}>
                          <span class="adm-couverture-lbl">{c.label}</span>
                          <span class="adm-jauge"><span style:width={`${x.episodes ? Math.min(100, (c.n / x.episodes) * 100) : 0}%`}></span></span>
                          <span class="adm-couverture-n">{c.n}/{x.episodes}</span>
                        </span>
                      {/each}
                    {:else}
                      <span class="v-tag {introTone(x.state)}">{introLabel(x)}</span>
                    {/if}
                  </span>
                  <span class="adm-saison-actions">
                    {#if x.state === 'trouvee' || x.state === 'rien'}
                      <button class="plbls-button plbls-button--compact plbls-button--contour" aria-expanded={open === k} aria-label={`Épisodes de la saison ${x.number} de ${s.title}`} onclick={() => void toggle(s, x)}>Épisodes <Icon name={open === k ? 'bas' : 'droite'} size={14} /></button>
                    {/if}
                    <button class="plbls-button plbls-button--compact plbls-button--contour" disabled={busy === k || busy === s.id || x.state === 'en_file' || x.state === 'en_cours'} aria-label={`Analyser la saison ${x.number} de ${s.title}`} onclick={() => void analyse(s, x)}><Icon name="actualise" size={14} /></button>
                  </span>
                </div>
                {#if x.error}<span class="v-note adm-err" role="alert"><Icon name="alerte" size={14} /> {x.error}</span>{/if}
                {#if open === k}
                  {#if !d}
                    <Loader />
                  {:else}
                    <table class="adm-episodes">
                      <thead><tr><th scope="col">Ép.</th><th scope="col">Titre</th><th scope="col">Intro</th><th scope="col">Générique</th><th scope="col">Durée</th></tr></thead>
                      <tbody>
                        {#each d.episodes as e (e.id)}
                          {@const part = outroShare(e)}
                          <tr>
                            <td class="adm-num">{e.number}</td>
                            <td class="truncate">{e.title}</td>
                            <td class:adm-manque={!e.intro}>{e.intro ? plage(e.intro.debut, e.intro.fin) : 'Non trouvée'}</td>
                            <td class:adm-manque={!e.outro}>{#if e.outro}{clock(e.outro.debut)}{#if part != null}{' '}<span class="v-note">({part} %)</span>{/if}{:else}Non trouvé{/if}</td>
                            <td class="adm-num">{e.duration ? clock(e.duration) : '—'}</td>
                          </tr>
                        {/each}
                      </tbody>
                    </table>
                  {/if}
                {/if}
              </li>
            {/each}
          </ul>
        </li>
      {/each}
    </ul>
  {/if}
{/if}
