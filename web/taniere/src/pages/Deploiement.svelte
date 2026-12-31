<script lang="ts">
  import { Alerte, Attente, BarreActions, Bouton, BoutonIcone, duree, EtatVide, pluriel, Segments } from '@plbls/ui-svelte'
  import { Lecture } from '$socle/lib/lecture.svelte'
  import { notify } from '$socle/lib/ui'
  import Plateau from '../components/Plateau.svelte'
  import { requestAt } from '../lib/api'
  import { deplacer, reprendre } from '../lib/plateau'
  import { hrefs } from '../lib/route.svelte'

  type EtatTache = 'attente' | 'en-cours' | 'a-confirmer' | 'ok' | 'echec' | 'arrete' | 'non-lance'
  interface Tache { uuid: string; name: string; step: number; state: EtatTache; message: string | null; seconds: number | null }
  interface Livraison { finished: boolean; stopping: boolean; warning: string | null; seconds: number; tasks: Tache[] }
  interface Services { services: { uuid: string; name: string; running: boolean; status: string }[]; order: string[][] | null }
  interface Passe { id: number; started_at: string; finished_at: string | null; by: string; tasks: { name: string; state: EtatTache }[] | null }

  const ABSENCE = 120
  const appel = <T,>(methode: string, chemin = '', corps?: unknown) => requestAt<T>('', methode, `/api/deploiement${chemin}`, corps)

  const services = new Lecture(() => appel<Services>('GET', '/services'), 'Coolify ne répond pas pour le moment.')
  const historique = new Lecture(() => appel<Passe[]>('GET', '/historique'))
  const ecarts = new Lecture(() => requestAt<{ composes: { service: string }[] }>('', 'GET', '/api/composes'))
  let livraison = $state.raw<Livraison | null>(null)
  let suivie = $state(false)
  let etapes = $state.raw<string[][]>([])
  let pris = $state('')
  let occupe = $state('')
  let coupee = $state(0)

  const liste = $derived(services.data?.services ?? [])
  const dernier = $derived(reprendre(services.data?.order ?? null, liste.map((s) => s.uuid)))
  const run = $derived(livraison && (suivie || !livraison.finished) ? livraison : null)
  const enCours = $derived(!!run && !run.finished)
  const nombre = $derived(etapes.flat().length)
  const taches = $derived(new Map((run?.tasks ?? []).map((t) => [t.uuid, t])))
  const etape = $derived(run?.tasks.find((t) => ['attente', 'en-cours', 'a-confirmer'].includes(t.state))?.step ?? -1)
  const ratees = $derived((run?.tasks ?? []).filter((t) => t.state === 'echec'))
  const intactes = $derived((run?.tasks ?? []).filter((t) => t.state === 'non-lance' || t.state === 'arrete'))
  const aConfirmer = $derived((run?.tasks ?? []).filter((t) => t.state === 'a-confirmer'))
  const nomDe = (uuid: string) => liste.find((s) => s.uuid === uuid)?.name ?? uuid
  const elle = $derived(run?.tasks.find((t) => t.name === 'taniere'))
  const revient = $derived(enCours && elle?.state === 'en-cours')
  const phrase = $derived(run
    ? revient ? 'Tanière redémarre' : enCours ? `Étape ${etape + 1} sur ${etapes.length}` : ratees.length ? 'Tout n’est pas passé' : intactes.length ? 'Arrêté en route' : 'Tout est à jour'
    : nombre ? `${pluriel(nombre, 'service')} à déployer` : 'Rien à déployer')
  const aide = $derived(run
    ? revient ? coupee > ABSENCE ? 'Elle ne répond toujours pas. Ouvre Coolify pour voir ce qui la bloque.' : 'Cette page attend son retour et montre le résultat toute seule. Garde-la ouverte.'
      : enCours ? 'Les services de cette étape redémarrent. La suite attend leur réponse.'
      : ratees.length ? `${ratees.map((t) => t.name).join(', ')} ${ratees.length > 1 ? 'ne répondent' : 'ne répond'} pas.${intactes.length ? ` ${pluriel(intactes.length, 'service')} pas ${intactes.length > 1 ? 'touchés' : 'touché'}.` : ''}`
        : intactes.length ? `${pluriel(intactes.length, 'service')} pas ${intactes.length > 1 ? 'touchés' : 'touché'}.` : 'Tous les services répondent.'
    : 'Rapproche deux services pour qu’ils partent ensemble. Éloigne-les pour qu’ils partent l’un après l’autre. L’ordre est gardé pour la prochaine fois. Tanière part toujours en dernier.')

  const etat = (uuid: string) => {
    const s = taches.get(uuid)?.state
    return s === 'ok' ? 'fait' : s === 'echec' ? 'rate' : s === 'en-cours' || s === 'a-confirmer' ? 'cours' : ''
  }
  const temps = (uuid: string) => {
    const t = taches.get(uuid)
    return t?.seconds == null ? null : t.seconds + (t.state === 'en-cours' ? coupee : 0)
  }
  const etatEtape = (i: number) => {
    const l = (run?.tasks ?? []).filter((t) => t.step === i)
    return !l.length ? '' : l.every((t) => t.state === 'ok') ? 'fait' : l.some((t) => t.state === 'echec') ? 'rate' : l.some((t) => t.state === 'en-cours' || t.state === 'a-confirmer') ? 'cours' : ''
  }
  const etapesDe = (l: Livraison) => l.tasks.reduce<string[][]>((e, t) => { (e[t.step] ??= []).push(t.uuid); return e }, [])

  async function suivre() {
    try {
      const lu = (await appel<{ current: Livraison | null }>('GET')).current
      const current = lu && { ...lu, tasks: lu.tasks.map((t) => ({ ...t, step: t.step - 1 })) }
      if (current && !current.finished && !suivie) { suivie = true; etapes = etapesDe(current) }
      if (current?.finished && livraison && !livraison.finished) { void historique.lire(); void services.lire(); void ecarts.lire() }
      livraison = current
      coupee = 0
    } catch (e) { coupee++; if (!livraison) notify.error(e, 'Le déploiement en cours n’a pas pu être lu.') }
  }
  void Promise.all([services.lire(), suivre()]).then(() => { if (!suivie) etapes = dernier })
  void historique.lire()
  void ecarts.lire()
  $effect(() => {
    if (!enCours) return
    const t = setInterval(() => void suivre(), 1000)
    return () => clearInterval(t)
  })

  async function agir(cle: string, f: () => Promise<unknown>) {
    occupe = cle
    try { await f(); await suivre() } catch (e) { notify.error(e, 'L’action n’a pas abouti. Réessaie.') } finally { occupe = '' }
  }
  const lancer = () => agir('lancer', async () => { pris = ''; livraison = null; await appel('POST', '/lancer', { steps: etapes }) })
  const poser = (ou: number | 'hors', nouvelle = false) => { etapes = deplacer(etapes, pris, ou, nouvelle) }
  const quand = (d: string) => new Date(d).toLocaleString('fr-FR', { dateStyle: 'medium', timeStyle: 'short' })
  const bilan = (p: Passe) => {
    if (!p.finished_at) return 'En cours'
    if (!p.tasks) return 'Bilan inconnu'
    const ok = p.tasks.filter((t) => t.state === 'ok').length
    const rate = p.tasks.filter((t) => t.state === 'echec').map((t) => t.name)
    return `${pluriel(ok, 'service passé', 'services passés')}${rate.length ? `, en échec : ${rate.join(', ')}` : ''}${ok + rate.length < p.tasks.length ? `, ${pluriel(p.tasks.length - ok - rate.length, 'pas touché', 'pas touchés')}` : ''}`
  }
</script>

<div class="ad-page">
  {#if !services.data}<Attente titre="Le déploiement n’est pas disponible" texte="Lecture des services…" erreur={services.erreur} reessayer={services.lire} />
  {:else}
    <div class="ad-rang">
      <div class="ad-grow ad-entete-plateau" role="status"><h2 class="ad-phrase">{phrase}</h2><p class="ad-doux">{aide}</p></div>
      {#if run}<p class="ad-chrono"><b>{duree(run.seconds + (enCours ? coupee : 0))}</b><small>{enCours ? 'depuis le départ' : 'au total'}</small></p>{/if}
      <div class="ad-rang">
        {#if revient}{:else if enCours}<Bouton variante="contour" danger disabled={run?.stopping || !!occupe} onclick={() => agir('arreter', () => appel('POST', '/arreter'))}>{run?.stopping ? 'Arrêt après cette étape' : 'Arrêter après cette étape'}</Bouton>
        {:else if run}<Bouton variante="contour" onclick={() => { suivie = false; etapes = dernier }}>Préparer un autre déploiement</Bouton>
        {:else}
          {#if JSON.stringify(etapes) !== JSON.stringify(dernier) && dernier.length}<Bouton variante="discret" onclick={() => { etapes = dernier; pris = '' }}>Reprendre le dernier ordre</Bouton>{/if}
          <Bouton icone="envoie" occupe={occupe === 'lancer'} disabled={!nombre} onclick={lancer}>{nombre ? `Déployer ${pluriel(nombre, 'service')}` : 'Déployer'}</Bouton>
        {/if}
      </div>
    </div>
    {#if run?.finished && elle?.state === 'ok'}<Alerte ton="ok" titre="Tanière est revenue">Recharge la page pour avoir sa nouvelle version.{#snippet action()}<Bouton compact onclick={() => location.reload()}>Recharger</Bouton>{/snippet}</Alerte>{/if}
    {#if run?.warning}<Alerte ton="attention">{run.warning}</Alerte>{/if}
    {#if !run && ecarts.data?.composes.length}<Alerte ton="attention">{pluriel(ecarts.data.composes.length, 'compose diffère', 'composes diffèrent')} du dépôt.{#snippet action()}<a class="plbls-button plbls-button--compact plbls-button--contour" href={hrefs.page('services', 'composes')}>Voir</a>{/snippet}</Alerte>{/if}
    {#each aConfirmer as t (t.uuid)}
      <Alerte ton="attention" titre="{t.name} : à toi de vérifier">{t.message ?? 'Ce service ne dit pas s’il va bien.'}{#snippet action()}<Bouton compact occupe={occupe === t.uuid} onclick={() => agir(t.uuid, () => appel('POST', '/confirmer', { uuid: t.uuid }))}>Il marche, continuer</Bouton>{/snippet}</Alerte>
    {/each}
    {#each ratees as t (t.uuid)}{#if t.message}<Alerte ton="danger" titre={t.name}>{t.message}</Alerte>{/if}{/each}
    <Plateau services={liste} bind:etapes bind:pris fige={!!run} {etat} {etatEtape} {temps} />
    {#if pris && !run}
      {@const i = etapes.findIndex((e) => e.includes(pris))}
      <BarreActions message="{nomDe(pris)}, {i < 0 ? 'pas cette fois' : `étape ${i + 1}`}">
        <Segments label="Déplacer ce service" valeur={i} options={[...etapes.map((_, j) => ({ valeur: j, label: `Étape ${j + 1}` })), { valeur: -1, label: 'Pas cette fois' }]} onchange={(v) => poser(v < 0 ? 'hors' : v)} />
        <Bouton variante="contour" compact icone="plus" onclick={() => poser(i < 0 ? etapes.length : i + 1, true)}>Nouvelle étape</Bouton>
        <BoutonIcone icone="x" label="Fermer" onclick={() => (pris = '')} />
      </BarreActions>
    {/if}
  {/if}
  <section class="ad-col" aria-labelledby="dep-histo">
    <h2 class="ad-h" id="dep-histo">Derniers déploiements</h2>
    {#if !historique.data}<Attente erreur={historique.erreur} reessayer={historique.lire} />
    {:else if historique.data.length}
      <ul class="ad-carte">{#each historique.data as p (p.id)}<li class="ad-l"><span class="ad-pt" class:dgr={p.tasks?.some((t) => t.state === 'echec')} class:off={!p.finished_at}></span><span class="t"><b>{quand(p.started_at)}</b><small>{bilan(p)}</small></span><small>{p.finished_at ? `en ${duree((Date.parse(p.finished_at) - Date.parse(p.started_at)) / 1000)}, ` : ''}par {p.by}</small></li>{/each}</ul>
    {:else}<EtatVide icone="envoie">Aucun déploiement lancé d'ici pour le moment.</EtatVide>{/if}
  </section>
</div>
