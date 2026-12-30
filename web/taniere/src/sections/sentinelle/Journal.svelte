<script lang="ts">
  import { Alerte, Attente, Bouton, BoutonIcone, ChampRecherche, EtatVide, Puce, Segments } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import { Lecture } from '$socle/lib/lecture.svelte'
  import { router } from '../../lib/route.svelte'
  import { app } from '../../lib/store.svelte'
  import { messageOf } from '$socle/lib/ui'
  import { sentinelleApi, type Filtres, type Ligne, type PageLignes } from './api'
  import { nomService, quand, resume } from './phrases'

  const sources = new Lecture(() => sentinelleApi.apercu('24h'))
  void sources.lire()
  const services = $derived((sources.data?.services ?? []).map((s) => s.source).sort())

  const lu = (cle: string) => router.parametre(cle)
  const filtres = $derived<Filtres>({ source: lu('source'), level: lu('niveau'), kind: lu('type'), q: lu('q'), ip: lu('ip'), user: lu('compte'), request: lu('requete') })
  const cle = $derived(JSON.stringify(filtres))
  const page = new Lecture<PageLignes>(() => sentinelleApi.journal(filtres), 'Impossible de lire le journal pour le moment.')
  let suite = $state(false)
  let erreurSuite = $state('')

  const nomCompte = app.nomDuCompte
  const puces = $derived([
    { cle: 'ip', nom: `Adresse ${filtres.ip}`, vu: filtres.ip },
    { cle: 'compte', nom: `Compte ${nomCompte(filtres.user ?? '')}`, vu: filtres.user },
    { cle: 'requete', nom: 'Une seule requête', vu: filtres.request },
  ].filter((p) => p.vu))
  const ton = (l: Ligne) => (l.level === 'ERROR' ? 'danger' : l.level === 'WARN' ? 'attention' : '')
  const TYPES = { requete: 'Requêtes', connexion: 'Connexions', action: 'Actions d’administration', consultation: 'Lectures de ce journal', vps: 'VPS' }
  const NIVEAU: Record<string, string> = { ERROR: 'Erreur', WARN: 'À surveiller' }
  const texte = (v: unknown) => (typeof v === 'object' ? JSON.stringify(v) : String(v))
  const champs = (l: Ligne) => [
    ['Message', l.message], ['Durée', l.duration_ms === null ? null : `${l.duration_ms.toLocaleString('fr-FR')} ms`], ['Route', l.route],
    ['Appareil', l.agent], ['Origine', l.target], ...Object.entries(l.details ?? {}).map(([k, v]) => [k, texte(v)]),
  ].filter((c): c is [string, string] => !!c[1])

  async function continuer() {
    const vue = page.data
    const demandee = cle
    if (!vue) return
    suite = true
    erreurSuite = ''
    try {
      const p = await sentinelleApi.journal({ ...filtres, before: String(vue.logs.at(-1)?.id) })
      if (demandee === cle && page.data === vue) page.data = { ...p, logs: [...vue.logs, ...p.logs] }
    } catch (e) {
      erreurSuite = messageOf(e, 'Impossible de lire la suite.')
    } finally {
      suite = false
    }
  }

  $effect(() => { cle; untrack(() => { erreurSuite = ''; void page.recommencer() }) })
</script>

<section class="film-section" aria-labelledby="sentinelle-journal">
  <div class="tete">
    <h2 id="sentinelle-journal">Journal</h2>
    <BoutonIcone icone="actualise" label="Actualiser le journal" onclick={page.lire} />
  </div>
  <div class="filtres">
    <ChampRecherche label="Rechercher dans le journal" placeholder="Message ou adresse de page" valeur={filtres.q} delai={300} onrecherche={(v: string) => router.regler({ q: v.trim() })} />
    <select class="plbls-select" aria-label="Service" value={filtres.source} onchange={(e) => router.regler({ source: e.currentTarget.value })}>
      <option value="">Tous les services</option>
      {#each services as s (s)}<option value={s}>{nomService(s)}</option>{/each}
    </select>
    <select class="plbls-select" aria-label="Type" value={filtres.kind} onchange={(e) => router.regler({ type: e.currentTarget.value })}>
      <option value="">Tous les types</option>
      {#each Object.entries(TYPES) as [valeur, nom] (valeur)}<option value={valeur}>{nom}</option>{/each}
    </select>
    <Segments label="Gravité" valeur={filtres.level ?? ''} onchange={(v: string) => router.regler({ niveau: v })} options={[{ valeur: '', label: 'Tout' }, { valeur: 'WARN', label: 'À surveiller' }, { valeur: 'ERROR', label: 'Erreurs' }]} />
  </div>
  {#if puces.length}
    <div class="puces">{#each puces as p (p.cle)}<Puce onretirer={() => router.regler({ [p.cle]: '' })} labelRetirer="Retirer le filtre {p.nom}">{p.nom}</Puce>{/each}</div>
  {/if}
  {#if !page.data}
    <Attente erreur={page.erreur} reessayer={page.lire} />
  {:else}
    {#if page.erreur}<Alerte ton="attention">{page.erreur}</Alerte>{/if}
    {#if !page.data.logs.length}
      <EtatVide icone="bouclier" texte="Aucune ligne ne correspond." />
    {:else}
      <ul class="lignes">
        {#each page.data.logs as l (l.id)}
          <li class={ton(l)}>
            <details>
              <summary>
                <time class="v-mono" datetime={l.at}>{quand(l.at)}</time>
                <strong>{nomService(l.source)}</strong>
                <span class="v-mono code">{#if NIVEAU[l.level]}<span class="niveau">{NIVEAU[l.level]}</span>{/if}{resume(l)}</span>
              </summary>
              <div class="detail">
                <dl>{#each champs(l) as [nom, valeur] (nom)}<div><dt>{nom}</dt><dd>{valeur}</dd></div>{/each}</dl>
                <div class="puces">
                  {#if l.ip}<Puce contour onclick={() => router.regler({ ip: l.ip! })}>Adresse {l.ip}</Puce>{/if}
                  {#if l.user}<Puce contour onclick={() => router.regler({ compte: l.user! })}>Compte {nomCompte(l.user)}</Puce>{/if}
                  {#if l.request}<Puce contour onclick={() => router.regler({ requete: l.request! })}>Toute la requête</Puce>{/if}
                </div>
              </div>
            </details>
          </li>
        {/each}
      </ul>
      {#if erreurSuite}<Alerte ton="danger">{erreurSuite}</Alerte>{/if}
      {#if page.data.more}<div><Bouton variante="contour" occupe={suite} onclick={continuer}>Afficher la suite</Bouton></div>{/if}
    {/if}
  {/if}
  {#if page.data}<p class="v-note">Les lignes courantes sont gardées {page.data.retention.routine_days} jours, les refus, les erreurs, les connexions, les actions d’administration et le VPS {page.data.retention.days} jours.</p>{/if}
</section>

<style>
  .tete, .filtres, .puces { display: flex; flex-wrap: wrap; align-items: center; gap: var(--espace-2) var(--espace-3); }
  .tete { justify-content: space-between; }
  .filtres > :global(:first-child) { flex: 1 1 220px; }
  .filtres > select { flex: 1 1 140px; max-width: 220px; width: auto; min-width: 0; }
  .lignes { margin: 0; padding: 0; overflow: hidden; list-style: none; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); }
  .lignes > li + li { border-top: 1px solid var(--trait); }
  .lignes > li.attention { --teinte: var(--attention); background: var(--attention-fond); }
  .lignes > li.danger { --teinte: var(--danger); background: var(--danger-fond); }
  summary { display: grid; grid-template-columns: 150px 100px minmax(0, 1fr); gap: 2px var(--espace-3); align-items: baseline; padding: var(--espace-2) var(--espace-4); font-size: 14px; list-style: none; cursor: pointer; }
  summary::-webkit-details-marker { display: none; }
  summary:focus-visible { outline: none; box-shadow: var(--anneau-in); }
  time { color: var(--encre-2); white-space: nowrap; }
  .code { overflow-wrap: anywhere; font-size: 14px; }
  .niveau { margin-right: 8px; color: var(--teinte); font-family: var(--f-texte); font-weight: 600; }
  .detail { display: flex; flex-direction: column; gap: var(--espace-3); padding: 0 var(--espace-4) var(--espace-3); }
  dl { display: grid; gap: 4px; margin: 0; font-size: 14px; }
  dl > div { display: grid; grid-template-columns: 110px minmax(0, 1fr); gap: var(--espace-3); }
  dt { color: var(--encre-2); overflow-wrap: anywhere; }
  dd { margin: 0; overflow-wrap: anywhere; }
  @media (max-width: 700px) {
    summary { grid-template-columns: auto minmax(0, 1fr); }
    .code { grid-column: 1 / -1; }
  }
</style>
