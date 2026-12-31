<script lang="ts">
  import { Alerte, Attente, Bouton, EtatVide, Icon, pluriel } from '@plbls/ui-svelte'
  import { completerEntete } from '$socle/lib/entete.svelte'
  import { Lecture } from '$socle/lib/lecture.svelte'
  import LogoService from '../components/LogoService.svelte'
  import LigneJournal from '../components/acces/LigneJournal.svelte'
  import { charger, libellesPermissions, type Catalogue, type EntreeJournal } from '../lib/acces.svelte'
  import { aTraiter, phraseAccueil } from '../lib/atraiter.svelte'
  import { accepter, refuser } from '../lib/demandes'
  import { hrefs } from '../lib/route.svelte'
  import { grenierApi } from '../sections/grenier/api'
  import { cartes, degres, place, titre } from '../sections/grenier/nas'
  import { problems, regieApi } from '../sections/regie/regie'
  import { ETATS, vigieApi, type Surveillance } from '../sections/vigie/api'

  type Etat = { ton: '' | 'att' | 'dgr' | 'off'; detail: string; services?: Surveillance[]; chiffres?: [string, string][] }
  const A = localStorage.getItem('variante') !== 'b'
  const inconnu: Etat = { ton: 'off', detail: 'Ne répond pas' }
  const journal = charger<EntreeJournal[]>(() => '/audit?limit=6')
  const catalogue = charger<Catalogue>(() => '/catalog')
  const noms = $derived(libellesPermissions(catalogue.data))
  const sites = new Lecture<Etat>(async () => {
    const liste = (await vigieApi.lister()).filter((m) => m.active)
    const n = liste.filter((m) => m.state === 'down').length
    return { services: liste, ...(n ? { ton: 'dgr' as const, detail: `${pluriel(n, 'service')} en panne` } : { ton: '' as const, detail: `${pluriel(liste.length, 'service')} en ligne` }) }
  })
  const nas = new Lecture<Etat>(async () => {
    const r = await grenierApi.derniere()
    if (!r.measurement) return { ton: 'off', detail: 'Aucune mesure reçue' }
    const l = cartes(r.measurement)
    const chaud = Math.max(...r.measurement.disques.flatMap((d) => d.temperatureC ?? []))
    const { libreOctets, totalOctets } = r.measurement.volume
    const chiffres: [string, string][] = []
    if (libreOctets !== null) chiffres.push(['Place libre', totalOctets ? `${place(libreOctets)} sur ${place(totalOctets)}` : place(libreOctets)])
    if (Number.isFinite(chaud)) chiffres.push(['Disque le plus chaud', degres(chaud)])
    return { ton: l.some((c) => c.ton === 'danger') ? 'dgr' : l.some((c) => c.ton === 'attention') ? 'att' : '', detail: titre(l), chiffres }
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

{#snippet services(l: Surveillance[])}
  <ul class="svcs">
    {#each l as m (m.id)}<li><a class={{ svc: true, dgr: m.state === 'down' }} href={hrefs.surveillances(String(m.id))}><LogoService nom={m.name} size={26} /><span class="v-ell">{m.name}</span><span class="v-sr">{ETATS[m.state].label}</span><span class="ad-pt {m.state === 'down' ? 'dgr' : m.state === 'up' ? '' : 'off'}"></span></a></li>{/each}
  </ul>
{/snippet}

<div class="ad-page">
  {#if A}
    <section class="etat" aria-label="État des serveurs">
      {#each etats as e, i (e.nom)}
        <div class={{ bloc: true, large: i === 0 }}>
          <a class="tete" href={e.href}><span class="ad-pt {e.ton}"></span><b>{e.nom}</b><small>{e.detail}</small><Icon name="droite" size={16} /></a>
          {#if e.services}{@render services(e.services)}{/if}
          {#if e.chiffres?.length}<dl>{#each e.chiffres as [k, v] (k)}<div><dt>{k}</dt><dd>{v}</dd></div>{/each}</dl>{/if}
        </div>
      {/each}
    </section>
  {:else}
    <nav class="resume" aria-label="État des serveurs">
      {#each etats as e (e.nom)}<a href={e.href}><span class="ad-pt {e.ton}"></span><b>{e.nom}</b><small>{e.detail}</small></a>{/each}
    </nav>
  {/if}
  <div class={{ 'ad-duo': A, 'ad-pile': !A, seule: !A }}>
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

<style>
  .etat { display: grid; grid-template-columns: minmax(0, 2fr) minmax(0, 1fr); gap: 12px; }
  .bloc { padding: 14px 18px 16px; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); }
  .large { grid-row: span 2; }
  .tete { display: flex; align-items: center; gap: 10px; text-decoration: none; }
  .tete small { flex: 1; color: var(--gris); font-size: 14px; }
  .svcs { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 6px; margin-top: 12px; }
  .svc { display: flex; align-items: center; gap: 10px; min-height: 44px; padding: 4px 12px 4px 10px; border-radius: var(--r-s); background: var(--papier); font-size: 14.5px; text-decoration: none; }
  .svc > .v-ell { flex: 1; }
  .svc:hover { background: var(--papier-2); }
  .svc.dgr { background: var(--danger-fond); font-weight: 600; }
  .svc .ad-pt { width: 8px; height: 8px; }
  dl { display: flex; flex-wrap: wrap; gap: 8px 28px; margin-top: 10px; }
  dt { color: var(--gris); font-size: 13.5px; }
  dd { font-weight: 600; font-variant-numeric: tabular-nums; }
  .resume { display: flex; flex-wrap: wrap; gap: 8px; }
  .resume a { display: flex; align-items: center; gap: 8px; min-height: 44px; padding: 0 16px; border-radius: 99px; background: var(--surface); box-shadow: var(--o1); text-decoration: none; }
  .resume small { color: var(--gris); font-size: 14px; }
  .seule { max-width: 780px; }
  @media (max-width: 820px) { .etat { grid-template-columns: minmax(0, 1fr); } .large { grid-row: auto; } .svcs { grid-template-columns: repeat(2, minmax(0, 1fr)); } .etat { order: 1; } .etat + .ad-duo { display: contents; } .etat + .ad-duo > .ad-pile { order: 2; } }
</style>
