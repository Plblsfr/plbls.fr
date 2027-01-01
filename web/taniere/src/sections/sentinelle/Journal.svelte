<script lang="ts">
  import { Alerte, Attente, Bouton, BoutonIcone, EtatVide, Etiquette, pluriel, Puce, Segments } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import { completerEntete } from '$socle/lib/entete.svelte'
  import { Lecture } from '$socle/lib/lecture.svelte'
  import LogoService from '../../components/LogoService.svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import { app } from '../../lib/store.svelte'
  import { messageOf } from '$socle/lib/ui'
  import { sentinelleApi, type Filtres, type Ligne, type PageLignes } from './api'
  import { bannie, bannir, bannis, peutBannir } from './bannis.svelte'
  import { lire, nomService, parJour } from './phrases'

  const sources = new Lecture(() => sentinelleApi.apercu('24h'))
  void sources.lire()
  void bannis.lire()
  const alertes = $derived(sources.data?.anomalies ?? [])
  const services = $derived((sources.data?.services ?? []).map((s) => s.source).sort())

  const lu = (cle: string) => router.parametre(cle)
  const filtres = $derived<Filtres>({ source: lu('source'), level: lu('niveau'), kind: lu('type'), q: lu('q'), ip: lu('ip'), user: lu('compte'), request: lu('requete'), during: lu('pendant') })
  const cle = $derived(JSON.stringify(filtres))
  const page = new Lecture<PageLignes>(() => sentinelleApi.journal(filtres), 'Impossible de lire le journal pour le moment.')
  let suite = $state(false)
  let erreurSuite = $state('')

  completerEntete(() => ({ recherche: { label: 'Rechercher dans le journal', placeholder: 'Message ou adresse de page', valeur: filtres.q ?? '', onrecherche: (v: string) => router.regler({ q: v.trim() }) } }))
  const nomCompte = app.nomDuCompte
  const puces = $derived([
    { cle: 'ip', nom: `Adresse ${filtres.ip}`, vu: filtres.ip },
    { cle: 'compte', nom: `Compte ${nomCompte(filtres.user ?? '')}`, vu: filtres.user },
    { cle: 'pendant', nom: 'Pendant une connexion SSH', vu: filtres.during },
    { cle: 'requete', nom: 'Une seule requête', vu: filtres.request },
  ].filter((p) => p.vu))
  const ton = (l: Ligne) => (l.level === 'ERROR' ? 'danger' : l.level === 'WARN' ? 'attention' : '')
  const TYPES = { requete: 'Requêtes', connexion: 'Connexions', action: 'Actions d’administration', consultation: 'Lectures de ce journal', vps: 'VPS' }
  const NIVEAU: Record<string, string> = { ERROR: 'Erreur', WARN: 'À surveiller' }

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

<section class="ad-col" aria-label="Journal des services">
  {#if alertes.length}
    <a class="etat" href={hrefs.page('securite')}>{pluriel(alertes.length, 'alerte')} depuis 24 heures<span class="v-note">{alertes[0].title}</span></a>
  {/if}
  <div class="filtres">
    <select class="plbls-select" aria-label="Service" value={filtres.source} onchange={(e) => router.regler({ source: e.currentTarget.value })}>
      <option value="">Tous les services</option>
      {#each services as s (s)}<option value={s}>{nomService(s)}</option>{/each}
    </select>
    <select class="plbls-select" aria-label="Type" value={filtres.kind} onchange={(e) => router.regler({ type: e.currentTarget.value })}>
      <option value="">Tous les types</option>
      {#each Object.entries(TYPES) as [valeur, nom] (valeur)}<option value={valeur}>{nom}</option>{/each}
    </select>
    <Segments label="Gravité" valeur={filtres.level ?? ''} onchange={(v: string) => router.regler({ niveau: v })} options={[{ valeur: '', label: 'Tout' }, { valeur: 'WARN', label: 'À surveiller' }, { valeur: 'ERROR', label: 'Erreurs' }]} />
    <BoutonIcone icone="actualise" label="Actualiser le journal" onclick={page.lire} />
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
      {#each parJour(page.data.logs) as j (j.titre)}
        <h2>{j.titre}</h2>
        <ul class="lignes">
          {#each j.lignes as { heure, l } (l.id)}
            {@const vue = lire(l, nomCompte)}
            <li class={ton(l)}>
              <details>
                <summary>
                  <time class="v-mono" datetime={l.at}>{heure}</time>
                  <span class="service"><LogoService nom={l.source} size={22} />{nomService(l.source)}</span>
                  <span class="texte">
                    <strong>{#if NIVEAU[l.level]}<span class="niveau">{NIVEAU[l.level]}</span>{/if}{vue.titre}</strong>
                    {#if vue.faits.length}<span class="faits">{vue.faits.join(' · ')}</span>{/if}
                  </span>
                  {#if l.ip && bannie(l.ip)}<span class="connue"><Etiquette ton="danger">Bannie</Etiquette></span>
                  {:else if vue.etat}<span class="connue"><Etiquette ton={vue.etat.ton}>{vue.etat.nom}</Etiquette></span>{/if}
                </summary>
                <div class="detail">
                  {#if vue.note}<p>{vue.note}</p>{/if}
                  {#if vue.champs.length}<dl>{#each vue.champs as [nom, valeur] (nom)}<div><dt>{nom}</dt><dd>{valeur}</dd></div>{/each}</dl>{/if}
                  <div class="puces">
                    {#if l.ip}<Puce contour onclick={() => router.regler({ ip: l.ip! })}>Adresse {l.ip}</Puce>{/if}
                    {#if peutBannir(l.ip)}<Bouton variante="contour" compact danger onclick={() => bannir(l.ip!, vue.titre)}>Bannir {l.ip}</Bouton>{/if}
                    {#if l.user}<Puce contour onclick={() => router.regler({ compte: l.user! })}>Compte {nomCompte(l.user)}</Puce>{/if}
                    {#if l.details?.genre === 'ssh' && l.details.session}<Puce contour onclick={() => router.regler({ source: '', niveau: '', type: '', q: '', ip: '', compte: '', requete: '', pendant: String(l.id) })}>Ce qui a été fait pendant</Puce>{/if}
                    {#if l.request}<Puce contour onclick={() => router.regler({ requete: l.request! })}>Toute la requête</Puce>{/if}
                  </div>
                </div>
              </details>
            </li>
          {/each}
        </ul>
      {/each}
      {#if erreurSuite}<Alerte ton="danger">{erreurSuite}</Alerte>{/if}
      {#if page.data.more}<div><Bouton variante="contour" occupe={suite} onclick={continuer}>Afficher la suite</Bouton></div>{/if}
    {/if}
  {/if}
  {#if page.data}<p class="v-note">Les lignes courantes sont gardées {page.data.retention.routine_days} jours, les refus, les erreurs, les connexions, les actions d’administration et le VPS {page.data.retention.days} jours.</p>{/if}
</section>

<style>
  .filtres, .puces { display: flex; flex-wrap: wrap; align-items: center; gap: var(--espace-2) var(--espace-3); }
  .filtres > :global(:last-child) { margin-left: auto; }
  .filtres > select { flex: 1 1 140px; max-width: 220px; width: auto; min-width: 0; }
  .lignes { margin: 0; padding: 0; overflow: hidden; list-style: none; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); }
  .lignes > li + li { border-top: 1px solid var(--trait); }
  .lignes > li.attention { --teinte: var(--attention); box-shadow: inset 3px 0 var(--attention); }
  .lignes > li.danger { --teinte: var(--danger); box-shadow: inset 3px 0 var(--danger); }
  summary { display: grid; grid-template-columns: 76px 130px minmax(0, 1fr) auto; gap: 2px var(--espace-3); align-items: center; min-height: 44px; padding: 6px var(--espace-4); font-size: 14px; list-style: none; cursor: pointer; }
  summary::-webkit-details-marker { display: none; }
  summary:focus-visible { outline: none; box-shadow: var(--anneau-in); }
  time { color: var(--encre-2); white-space: nowrap; }
  .etat { display: flex; flex-wrap: wrap; gap: 0 12px; padding: 10px var(--espace-4); color: inherit; font-weight: 600; text-decoration: none; border-radius: var(--r-l); background: var(--attention-fond); }
  .etat:focus-visible { outline: none; box-shadow: var(--anneau); }
  summary:hover { background: var(--surface-2); }
  h2 { margin: var(--espace-2) 0 0; font-size: 14px; color: var(--encre-2); }
  .texte { display: flex; flex-wrap: wrap; align-items: baseline; gap: 0 12px; min-width: 0; overflow-wrap: anywhere; }
  .texte strong { font-size: 15px; }
  .service, .faits { color: var(--encre-2); }
  .service { display: flex; align-items: center; gap: 8px; }
  .niveau { margin-right: 8px; color: var(--teinte); }
  .detail { display: flex; flex-direction: column; gap: var(--espace-3); padding: 0 var(--espace-4) var(--espace-3); }
  .detail p { margin: 0; font-size: 14px; }
  dl { display: grid; gap: 4px; margin: 0; font-size: 14px; }
  dl > div { display: grid; grid-template-columns: 110px minmax(0, 1fr); gap: var(--espace-3); }
  dt { color: var(--encre-2); overflow-wrap: anywhere; }
  dd { margin: 0; overflow-wrap: anywhere; }
  @media (max-width: 700px) {
    summary { grid-template-columns: auto minmax(0, 1fr); }
    .texte, .connue { grid-column: 1 / -1; }
  }
</style>
