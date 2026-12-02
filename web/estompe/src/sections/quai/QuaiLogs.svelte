<script lang="ts">
  import { untrack } from 'svelte'
  import Icon from '../../components/Icon.svelte'
  import { notify } from '../../lib/ui'
  import { SuiviLogs } from './quai.svelte'
  import { champsLisibles, DEPUIS, heureLog, NIVEAUX, nomRetention, passeFiltres, surveillanceApi, toneNiveau, validerRetention, type FiltresLogs, type LigneLog, type Niveau, type RetentionLogs } from './surveillance'

  let { nom, conteneurs, administrer }: { nom: string; conteneurs: string[]; administrer: boolean } = $props()

  type Mode = 'direct' | 'historique'
  let mode = $state<Mode>('direct')
  let saisie = $state('')
  let q = $state('')
  let level = $state<Niveau | ''>('')
  let container = $state('')
  let depuis = $state('1h')
  let historique = $state.raw<LigneLog[]>([])
  let suite = $state<string | null>(null)
  let chargement = $state(false)
  let retention = $state.raw<RetentionLogs | null>(null)
  let ouvertes = $state.raw<Set<number>>(new Set())
  let colle = $state(true)
  let console_ = $state<HTMLElement>()
  let reglage = $state<{ lignes: number | null; jours: number | null } | null>(null)
  let enregistrement = $state(false)

  const suivi = new SuiviLogs()
  const filtres = $derived<FiltresLogs>({ q, level, container })
  const lignes = $derived(mode === 'direct' ? suivi.lignes.filter((l) => passeFiltres(l, filtres)) : historique)
  const plusieurs = $derived(conteneurs.length > 1 || new Set(lignes.map((l) => l.container)).size > 1)
  const erreursReglage = $derived(reglage ? validerRetention(reglage.lignes, reglage.jours) : [])

  $effect(() => {
    const t = setTimeout(() => (q = saisie.trim()), 300)
    return () => clearTimeout(t)
  })

  $effect(() => {
    const f = { ...filtres }
    if (mode !== 'direct') return
    untrack(() => { colle = true; void suivi.suivre(nom, f) })
    return () => suivi.arreter()
  })

  $effect(() => {
    const f = { ...filtres, since: depuis }
    if (mode !== 'historique') return
    untrack(() => void chargerHistorique(f))
  })

  $effect(() => {
    if (retention) return
    untrack(() => surveillanceApi.logs(nom, { q: '', level: '', container: '', since: '1m' }).then((p) => (retention ??= p.retention), () => {}))
  })

  $effect(() => {
    lignes.length
    if (console_ && colle) console_.scrollTop = console_.scrollHeight
  })

  async function chargerHistorique(f: FiltresLogs, avant?: string) {
    chargement = true
    try {
      const p = await surveillanceApi.logs(nom, f, avant)
      const anciennes = p.lines.toReversed()
      if (avant) {
        const el = console_
        const hauteur = el?.scrollHeight ?? 0
        historique = [...anciennes, ...historique]
        requestAnimationFrame(() => { if (el) el.scrollTop += el.scrollHeight - hauteur })
      } else {
        historique = anciennes
        colle = true
      }
      suite = p.next
      retention = p.retention
    } catch (e) { notify.error(e, 'Les logs n’ont pas pu être lus') } finally { chargement = false }
  }

  function defiler() {
    const el = console_
    if (!el) return
    colle = el.scrollHeight - el.scrollTop - el.clientHeight < 24
  }

  function enBas() {
    colle = true
    if (console_) console_.scrollTop = console_.scrollHeight
  }

  function basculer(id: number) {
    const s = new Set(ouvertes)
    if (s.has(id)) s.delete(id)
    else s.add(id)
    ouvertes = s
  }

  async function enregistrer(globale: boolean) {
    const r = reglage
    if (!r || (!globale && erreursReglage.length)) return
    enregistrement = true
    try {
      const res = await surveillanceApi.retention(nom, globale ? null : r.lignes, globale ? null : r.jours)
      retention = res.retention
      reglage = null
      notify.ok('Rétention des logs enregistrée.')
    } catch (e) { notify.error(e, 'La rétention n’a pas pu être enregistrée') } finally { enregistrement = false }
  }
</script>

<div class="ql">
  <div class="ql-barre">
    <div class="qa-segments ql-modes" role="group" aria-label="Mode">
      <button class="qa-segment" aria-pressed={mode === 'direct'} onclick={() => (mode = 'direct')}>En direct</button>
      <button class="qa-segment" aria-pressed={mode === 'historique'} onclick={() => (mode = 'historique')}>Plage passée</button>
    </div>
    <label class="ql-champ ql-champ--large"><span class="plbls-sr-only">Rechercher dans les logs</span>
      <input class="plbls-input" type="search" placeholder="Rechercher" bind:value={saisie} maxlength="200" />
    </label>
    <label class="ql-champ">Niveau
      <select class="plbls-select" bind:value={level}>
        <option value="">Tous</option>
        {#each NIVEAUX as n (n)}<option value={n}>{n} et plus</option>{/each}
      </select>
    </label>
    {#if conteneurs.length > 1}
      <label class="ql-champ">Conteneur
        <select class="plbls-select" bind:value={container}>
          <option value="">Tous</option>
          {#each conteneurs as c (c)}<option value={c}>{c}</option>{/each}
        </select>
      </label>
    {/if}
    {#if mode === 'historique'}
      <label class="ql-champ">Depuis
        <select class="plbls-select" bind:value={depuis}>
          {#each DEPUIS as d (d.id)}<option value={d.id}>{d.label}</option>{/each}
        </select>
      </label>
    {:else}
      <button class="plbls-button plbls-button--compact plbls-button--contour" onclick={() => suivi.basculer()} aria-pressed={suivi.pause}>
        <Icon name={suivi.pause ? 'lecture' : 'pause'} size={14} /> {suivi.pause ? 'Reprendre' : 'Pause'}
      </button>
    {/if}
  </div>

  <div class="ql-etat qa-petit" role="status">
    {#if mode === 'direct'}
      {#if suivi.enCours && !suivi.pause}<span class="ql-direct"><span class="qa-pastille qa-pastille--ok" aria-hidden="true"></span>Suivi en direct</span>
      {:else if suivi.pause}<span>En pause{suivi.enAttente.length ? ` · ${suivi.enAttente.length} ${suivi.enAttente.length > 1 ? 'nouvelles lignes' : 'nouvelle ligne'} en attente` : ''}</span>{/if}
      {#if suivi.perdues}<span class="v-tag att">{suivi.perdues.toLocaleString('fr-FR')} {suivi.perdues > 1 ? 'lignes non transmises' : 'ligne non transmise'} (débit trop élevé)</span>{/if}
      {#if suivi.coupe}<span class="qa-rouge">{suivi.coupe} <button class="plbls-button plbls-button--lien" onclick={() => void suivi.suivre(nom, filtres, true)}>Reprendre le suivi</button></span>{/if}
    {:else}
      <span>{historique.length} {historique.length > 1 ? 'lignes' : 'ligne'}{chargement ? ' · lecture…' : ''}</span>
    {/if}
  </div>

  <div class="ql-cadre">
    <div class="qa-console ql-console" bind:this={console_} onscroll={defiler} role="log" aria-label="Logs de {nom}" aria-live={mode === 'direct' && !suivi.pause ? 'polite' : 'off'} tabindex="-1">
      {#if mode === 'historique' && suite}
        <button class="plbls-button plbls-button--compact plbls-button--discret ql-plus" disabled={chargement} onclick={() => void chargerHistorique({ ...filtres, since: depuis }, suite ?? undefined)}>Plus anciens</button>
      {/if}
      {#each lignes as l (l.id)}
        {@const json = champsLisibles(l.fields)}
        <div class="ql-ligne" class:ql-ligne--stderr={l.stream === 'stderr'}>
          <span class="qa-console-heure" title={l.t}>{heureLog(l.t)}</span>
          {#if l.level}<span class="ql-niveau ql-niveau--{toneNiveau(l.level)}">{l.level}</span>{/if}
          {#if plusieurs}<span class="ql-conteneur">{l.container}</span>{/if}
          {#if json}
            <button class="ql-deplier" aria-expanded={ouvertes.has(l.id)} onclick={() => basculer(l.id)}><span aria-hidden="true">{ouvertes.has(l.id) ? '▾' : '▸'}</span><span class="plbls-sr-only">Champs</span></button>
          {:else}
            <span class="ql-deplier ql-deplier--vide" aria-hidden="true"></span>
          {/if}
          <span class="ql-message">{l.message}</span>
          {#if json && ouvertes.has(l.id)}<pre class="ql-champs">{json}</pre>{/if}
        </div>
      {:else}
        <div class="qa-console-heure">{mode === 'direct' ? (suivi.enCours ? 'En attente de lignes…' : 'Aucune ligne.') : chargement ? 'Lecture…' : 'Aucune ligne sur cette période.'}</div>
      {/each}
    </div>
    {#if !colle && lignes.length}
      <button class="plbls-button plbls-button--compact ql-bas" onclick={enBas}><Icon name="bas" size={14} /> Dernières lignes</button>
    {/if}
  </div>

  {#if retention}
    <div class="ql-retention">
      <span class="qa-petit">Rétention : {nomRetention(retention)}. Valeurs secrètes du coffre masquées.</span>
      {#if administrer && !reglage}<button class="plbls-button plbls-button--lien" onclick={() => (reglage = { lignes: retention?.max_lines ?? null, jours: retention?.days ?? null })}>Régler</button>{/if}
    </div>
    {#if reglage}
      <form class="qa-carte ql-reglage" onsubmit={(e) => { e.preventDefault(); void enregistrer(false) }}>
        <h3 class="v-titre qa-petit-titre">Rétention des logs de {nom}</h3>
        <div class="ql-champs-reglage">
          <label class="plbls-field"><span class="plbls-field__label">Lignes gardées au plus</span><input class="plbls-input" type="number" min="1000" max="1000000" step="1000" bind:value={reglage.lignes} /></label>
          <label class="plbls-field"><span class="plbls-field__label">Jours gardés</span><input class="plbls-input" type="number" min="1" max="90" bind:value={reglage.jours} /></label>
        </div>
        {#each erreursReglage as e (e)}<p class="v-note qa-rouge">{e}</p>{/each}
        <p class="v-note">Les lignes en trop sont purgées aussitôt, les plus anciennes d’abord.</p>
        <div class="ql-actions">
          <button type="submit" class="plbls-button plbls-button--compact" disabled={enregistrement || !!erreursReglage.length}>Enregistrer</button>
          {#if retention.custom}<button type="button" class="plbls-button plbls-button--compact plbls-button--contour" disabled={enregistrement} onclick={() => void enregistrer(true)}>Revenir au réglage global</button>{/if}
          <button type="button" class="plbls-button plbls-button--compact plbls-button--discret" onclick={() => (reglage = null)}>Annuler</button>
        </div>
      </form>
    {/if}
  {/if}
</div>

<style>
  .ql { display: flex; flex-direction: column; gap: var(--espace-3); }
  .ql-barre { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; }
  .ql-champ { display: flex; gap: var(--espace-2); align-items: center; font-size: 14px; color: var(--encre-2); }
  .ql-champ--large { flex: 1 1 200px; }
  .ql-champ--large input { width: 100%; border-radius: var(--r-p); }
  .ql-champ select { min-height: 36px; }
  .ql-etat { display: flex; flex-wrap: wrap; gap: 8px 14px; align-items: center; min-height: 22px; }
  .ql-direct { display: inline-flex; gap: 6px; align-items: center; }
  .ql-cadre { position: relative; }
  .ql-console { height: min(62vh, 560px); max-height: none; padding: 12px 14px; }
  .ql-plus { display: block; margin: 0 auto 8px; color: var(--dock-texte); }
  .ql-ligne { display: flex; flex-wrap: wrap; gap: 0 10px; align-items: baseline; padding: 1px 0; }
  .ql-ligne--stderr .ql-message { color: color-mix(in srgb, var(--attention) 35%, var(--dock-texte)); }
  .ql-ligne .qa-console-heure { flex: none; }
  .ql-niveau { flex: none; min-width: 5ch; font-weight: 600; text-transform: uppercase; font-size: 11px; opacity: 0.85; }
  .ql-niveau--info { color: color-mix(in srgb, var(--info) 55%, var(--dock-texte)); opacity: 1; }
  .ql-niveau--att { color: color-mix(in srgb, var(--attention) 60%, var(--dock-texte)); opacity: 1; }
  .ql-niveau--dgr { color: color-mix(in srgb, var(--danger) 65%, var(--dock-texte)); opacity: 1; }
  .ql-conteneur { flex: none; min-width: 19ch; opacity: 0.6; }
  .ql-deplier { flex: none; padding: 0 4px; border: 0; border-radius: var(--r-xs); background: none; color: inherit; font: inherit; cursor: pointer; }
  .ql-deplier--vide { width: 1ch; cursor: default; }
  .ql-deplier:hover { background: rgb(255 255 255 / 10%); }
  .ql-deplier:focus-visible { outline: none; box-shadow: 0 0 0 2px var(--dock-texte); }
  .ql-message { flex: 1 1 260px; min-width: 0; white-space: pre-wrap; overflow-wrap: anywhere; }
  .ql-champs { flex-basis: 100%; margin: 4px 0 6px; padding: 8px 10px; border-radius: var(--r-xs); background: rgb(255 255 255 / 6%); white-space: pre-wrap; overflow-wrap: anywhere; font: inherit; }
  .ql-bas { position: absolute; right: 16px; bottom: 12px; box-shadow: var(--o2); }
  .ql-retention { display: flex; flex-wrap: wrap; gap: 6px 12px; align-items: baseline; }
  .ql-reglage { display: flex; flex-direction: column; gap: var(--espace-3); }
  .ql-reglage p { margin: 0; }
  .ql-champs-reglage { display: flex; flex-wrap: wrap; gap: var(--espace-3); }
  .ql-champs-reglage label { flex: 1 1 180px; }
  .ql-champs-reglage input { width: 100%; box-sizing: border-box; }
  .ql-actions { display: flex; flex-wrap: wrap; gap: 10px; }
</style>
