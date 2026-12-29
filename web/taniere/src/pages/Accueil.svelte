<script lang="ts">
  import { Alerte, Attente, Bouton, EtatVide, Icon, octets, pluriel } from '@plbls/ui-svelte'
  import { Lecture } from '$plbls/lib/lecture.svelte'
  import { api } from '../lib/api'
  import { aTraiter, phraseAccueil } from '../lib/atraiter.svelte'
  import { accepter, refuser } from '../lib/demandes'
  import { hrefs } from '../lib/route.svelte'
  import { grenierApi } from '../sections/grenier/api'
  import { cartes, titre } from '../sections/grenier/nas'
  import { problems, regieApi } from '../sections/regie/regie'
  import { vigieApi } from '../sections/vigie/api'

  type Etat = { ton: '' | 'att' | 'dgr' | 'off'; detail: string }
  const inconnu: Etat = { ton: 'off', detail: 'Ne répond pas' }
  const direct = new Lecture(() => api.adminLive())
  const chiffres = new Lecture(() => api.adminStats())
  const journal = new Lecture(() => api.adminLog())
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
    { nom: 'Médias', href: hrefs.medias('sante'), lu: medias },
  ].map(({ nom, href, lu }) => ({ nom, href, ...(lu.data ?? (lu.erreur ? inconnu : { ton: 'off' as const, detail: 'Lecture…' })) })))
  const enVocal = $derived((direct.data?.voice ?? []).flatMap((v) => v.participants).length)
  const presents = $derived([...new Set((direct.data?.online ?? []).map((o) => o.pseudo))])
  const nombre = (n: number) => n.toLocaleString('fr-FR')
  const quand = (d: string) => new Date(d).toLocaleString('fr-FR', { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' })
  let occupe = $state('')
  const agir = async (cle: string, f: () => Promise<unknown>) => { occupe = cle; try { await f() } finally { occupe = '' } }

  $effect(() => {
    void chiffres.lire()
    void journal.lire()
    const relire = () => { if (!document.hidden) for (const l of [direct, sites, nas, medias]) void l.lire() }
    relire()
    const t = setInterval(relire, 30_000)
    return () => clearInterval(t)
  })
</script>

<div class="ad-page">
  {#if aTraiter.lu}<h2 class="ad-phrase">{phraseAccueil(aTraiter.attentes.total)}</h2>{/if}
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
    <section class="ad-col" aria-labelledby="acc-etat">
      <h2 class="ad-h" id="acc-etat">État des serveurs</h2>
      <div class="ad-carte">
        {#each etats as e (e.nom)}<a class="ad-l b" href={e.href}><span class="ad-pt {e.ton}"></span><span class="t"><b>{e.nom}</b><small>{e.detail}</small></span><Icon name="droite" size={16} /></a>{/each}
      </div>
    </section>
  </div>
  {#if chiffres.data}
    {@const c = chiffres.data}
    <dl class="ad-chiffres">
      <div><dt>En ligne maintenant</dt><dd>{direct.data ? presents.length : '…'}</dd><small>{enVocal ? `${enVocal} dans un salon vocal` : presents.slice(0, 4).join(', ') || 'Personne'}</small></div>
      <div><dt>Utilisateurs</dt><dd>{nombre(c.users)}</dd><small>{c.new_users_7d} de plus cette semaine</small></div>
      <div><dt>Messages en 24 h</dt><dd>{nombre(c.messages_24h)}</dd><small>{nombre(c.messages)} en tout</small></div>
      <div><dt>Fichiers envoyés</dt><dd>{octets(c.storage_bytes)}</dd><small>{pluriel(c.files, 'fichier')}</small></div>
    </dl>
  {:else}<Attente erreur={chiffres.erreur} reessayer={chiffres.lire} />{/if}
  <section class="ad-col" aria-labelledby="acc-journal">
    <div class="ad-rang"><h2 class="ad-h ad-grow" id="acc-journal">Derniers évènements</h2><a class="plbls-button plbls-button--lien" href={hrefs.journal('administration')}>Tout le journal</a></div>
    {#if !journal.data}<Attente erreur={journal.erreur} reessayer={journal.lire} />
    {:else if journal.data.length}
      <ul class="ad-carte">{#each journal.data.slice(0, 6) as j}<li class="ad-l"><small class="ad-date">{quand(j.at)}</small><span class="t"><span><b>{j.actor}</b> {j.action}{j.target ? ` : ${j.target}` : ''}</span></span></li>{/each}</ul>
    {:else}<p class="v-note">Aucune action pour le moment.</p>{/if}
  </section>
</div>
