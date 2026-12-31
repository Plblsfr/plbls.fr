<script lang="ts">
  import { Alerte, Attente, Bouton, EtatVide, Icon, pluriel } from '@plbls/ui-svelte'
  import { completerEntete } from '$socle/lib/entete.svelte'
  import { Lecture } from '$socle/lib/lecture.svelte'
  import LigneJournal from '../components/acces/LigneJournal.svelte'
  import { charger, libellesPermissions, type Catalogue, type EntreeJournal } from '../lib/acces.svelte'
  import { aTraiter, phraseAccueil } from '../lib/atraiter.svelte'
  import { accepter, refuser } from '../lib/demandes'
  import { hrefs } from '../lib/route.svelte'
  import { grenierApi } from '../sections/grenier/api'
  import { cartes, titre } from '../sections/grenier/nas'
  import { problems, regieApi } from '../sections/regie/regie'
  import { vigieApi } from '../sections/vigie/api'

  type Etat = { ton: '' | 'att' | 'dgr' | 'off'; detail: string }
  const inconnu: Etat = { ton: 'off', detail: 'Ne répond pas' }
  const journal = charger<EntreeJournal[]>(() => '/audit?limit=6')
  const catalogue = charger<Catalogue>(() => '/catalog')
  const noms = $derived(libellesPermissions(catalogue.data))
  const sites = new Lecture<Etat>(async () => {
    const liste = (await vigieApi.lister()).filter((m) => m.active)
    const n = liste.filter((m) => m.state === 'down').length
    return n ? { ton: 'dgr', detail: `${pluriel(n, 'service')} en panne` } : { ton: '', detail: `${pluriel(liste.length, 'service')} en ligne` }
  })
  const nas = new Lecture<Etat>(async () => {
    const r = await grenierApi.derniere()
    if (!r.measurement) return { ton: 'off', detail: 'Aucune mesure reçue' }
    const l = cartes(r.measurement)
    return { ton: l.some((c) => c.ton === 'danger') ? 'dgr' : l.some((c) => c.ton === 'attention') ? 'att' : '', detail: titre(l) }
  })
  const medias = new Lecture<Etat>(async () => {
    const n = problems(await regieApi.status())
    return n ? { ton: 'att', detail: `${pluriel(n, 'point')} à regarder` } : { ton: '', detail: 'Tout va bien' }
  })
  const etats = $derived([
    { nom: 'Services', href: hrefs.surveillances(), lu: sites },
    { nom: 'NAS', href: hrefs.page('machines', 'nas'), lu: nas },
    { nom: 'Médias', href: hrefs.medias('outils'), lu: medias },
  ].map(({ nom, href, lu }) => ({ nom, href, ...(lu.data ?? (lu.erreur ? inconnu : { ton: 'off' as const, detail: 'Lecture…' })) })))
  completerEntete(() => (aTraiter.lu ? { titre: phraseAccueil(aTraiter.attentes.total) } : {}))
  let occupe = $state('')
  const agir = async (cle: string, f: () => Promise<unknown>) => { occupe = cle; try { await f() } finally { occupe = '' } }

  $effect(() => {
    const relire = () => { if (!document.hidden) for (const l of [sites, nas, medias]) void l.lire() }
    relire()
    const t = setInterval(relire, 30_000)
    return () => clearInterval(t)
  })
</script>

<div class="ad-page">
  <div class="ad-duo">
    <section class="ad-col" aria-labelledby="acc-traiter">
      <h2 class="ad-h" id="acc-traiter">À traiter</h2>
      {#if !aTraiter.lu}<Attente erreur={aTraiter.erreur} reessayer={aTraiter.relire} />
      {:else}
        {#if aTraiter.erreur || aTraiter.illisibles.length}<Alerte ton="attention">{aTraiter.erreur || `Pas pu lire : ${aTraiter.illisibles.join(', ')}.`}</Alerte>{/if}
        {#if aTraiter.lignes.length}
          <ul class="ad-carte">
            {#each aTraiter.lignes as l (l.cle)}
              <li class="ad-l">
                <span class="ad-ic {l.ton}"><Icon name={l.icone} size={18} /></span>
                <span class="t"><b>{l.texte}</b><small>{l.detail}</small></span>
                <span class="ad-rang">
                  {#if l.demande}
                    {@const d = l.demande}
                    <Bouton variante="discret" compact disabled={!!occupe} onclick={() => agir(l.cle, () => refuser(d))} aria-label="Refuser : {l.texte}">Refuser</Bouton>
                    <Bouton compact occupe={occupe === l.cle} disabled={!!occupe} onclick={() => agir(l.cle, () => accepter(d))} aria-label="Donner l'accès : {l.texte}">Donner l'accès</Bouton>
                  {:else}<a class="plbls-button plbls-button--contour plbls-button--compact" href={l.href} aria-label="{l.action} : {l.texte}">{l.action}</a>{/if}
                </span>
              </li>
            {/each}
          </ul>
        {:else if !aTraiter.illisibles.length}<EtatVide icone="ok" titre="Rien n'attend">Les demandes, les retours et les pannes arriveront ici.</EtatVide>{/if}
      {/if}
    </section>
    <div class="ad-pile">
      <section class="ad-col" aria-labelledby="acc-etat">
        <h2 class="ad-h" id="acc-etat">État des serveurs</h2>
        <div class="ad-carte">
          {#each etats as e (e.nom)}<a class="ad-l b" href={e.href}><span class="ad-pt {e.ton}"></span><span class="t"><b>{e.nom}</b><small>{e.detail}</small></span><Icon name="droite" size={16} /></a>{/each}
        </div>
      </section>
      <section class="ad-col" aria-labelledby="acc-journal">
        <div class="ad-rang"><h2 class="ad-h ad-grow" id="acc-journal">Derniers évènements</h2><a class="plbls-button plbls-button--lien" href={hrefs.journal('administration')}>Tout le journal</a></div>
        {#if !journal.data}<Attente erreur={journal.error} reessayer={journal.reload} />
        {:else if journal.data.length}
          <ul class="ad-suite">{#each journal.data as l (l.id)}<LigneJournal ligne={l} {noms} court />{/each}</ul>
        {:else}<p class="v-note">Aucune action pour le moment.</p>{/if}
      </section>
    </div>
  </div>
</div>
