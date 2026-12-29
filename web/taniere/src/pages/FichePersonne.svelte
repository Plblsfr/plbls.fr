<script lang="ts">
  import { Alerte, Attente, Bouton, BoutonIcone, ChampRecherche, confirmer, Etiquette, Icon, Interrupteur, menuFrom, pluriel, Puce } from '@plbls/ui-svelte'
  import { completerEntete } from '$plbls/lib/entete.svelte'
  import { Lecture } from '$plbls/lib/lecture.svelte'
  import { notify } from '$plbls/lib/ui'
  import type { AdminUser } from '$plbls/lib/types'
  import Avatar from '../components/Avatar.svelte'
  import ChoixCompte from '../components/acces/ChoixCompte.svelte'
  import FormLiaison from '../components/acces/FormLiaison.svelte'
  import FormRegle from '../components/acces/FormRegle.svelte'
  import LigneJournal from '../components/acces/LigneJournal.svelte'
  import NomRessource from '../components/acces/NomRessource.svelte'
  import { charger, correspond, ecrire, enc, ETATS, executer, libellesPermissions, nomPersonne, quand, resumeEffectif, typeDe, venue, type Catalogue, type CompteDetail, type CompteResume, type EffectifsExpliques, type EntreeJournal, type LiaisonVue, type RegleVue } from '../lib/acces.svelte'
  import { api } from '../lib/api'
  import { aTraiter, phraseDemande } from '../lib/atraiter.svelte'
  import { accepter, donnerEntree, refuser } from '../lib/demandes'
  import { basculer, ouvert, PLBLS, servicesDe, sourceDe } from '../lib/droits'
  import { hrefs } from '../lib/route.svelte'
  import { app } from '../lib/store.svelte'

  let { sub }: { sub: string } = $props()
  const catalogue = charger<Catalogue>(() => '/catalog')
  const detail = charger<CompteDetail>(() => `/accounts/${enc(sub)}`)
  const effectifs = charger<EffectifsExpliques>(() => `/accounts/${enc(sub)}/effective`)
  const journal = charger<EntreeJournal[]>(() => `/audit?subject=${enc(sub)}&limit=30`)
  const badges = new Lecture(() => api.adminBadges())
  void badges.lire()

  let ajout = $state<'' | 'role' | 'exception' | 'copie'>('')
  let occupe = $state('')
  let cherche = $state('')
  let trouve = $state.raw<AdminUser | undefined>()
  const compte = $derived(app.duCompte(sub) ?? trouve)
  const demandes = $derived(aTraiter.attentes.access.filter((d) => d.sub === sub))
  const entree = $derived(demandes.find((d) => d.permission === PLBLS))
  const nom = $derived(app.nomDuCompte(sub, detail.data ? nomPersonne(detail.data.account) : (demandes[0]?.name ?? '')))
  const permissions = $derived(effectifs.data?.permissions ?? [])
  const noms = $derived(libellesPermissions(catalogue.data))
  const services = $derived(servicesDe(catalogue.data?.apps ?? []).map((s) => ({ ...s, effectif: permissions.find((e) => e.permission === s.entree.name) })))
  const dedans = $derived(!effectifs.data || ouvert(permissions.find((e) => e.permission === PLBLS)))
  const ouvertures = $derived(new Set(services.map((s) => s.entree.name)))
  const exceptions = $derived((detail.data?.rules ?? []).filter((r) => r.resource !== '*' || !ouvertures.has(r.permission) || r.expires_at))
  const tous = $derived(cherche.trim() ? permissions.filter((e) => { const p = noms.get(e.permission); return correspond(cherche, p?.label, p?.description, p?.category, e.permission) }) : [])
  const miens = $derived((badges.data ?? []).filter((b) => b.holders.some((h) => h.id === compte?.id)).map((b) => b.id))

  $effect(() => {
    if (app.duCompte(sub) || !detail.data) return
    const q = detail.data.account.display_name ?? detail.data.account.email ?? ''
    api.adminUsers(q).then((l) => { trouve = l.find((u) => u.sub === sub) }, () => {})
  })

  const recharger = () => Promise.all([detail.reload(), effectifs.reload(), journal.reload()])
  async function agir(cle: string, f: () => Promise<unknown>) {
    occupe = cle
    try { if ((await f()) !== null) await recharger() } finally { occupe = '' }
  }
  const retirerRegle = (id: string) => ecrire('DELETE', `/rules/${id}`)

  const changer = (permission: string, service: string, on: boolean) => agir(permission, async () => {
    const b = basculer(permissions.find((e) => e.permission === permission), permission, detail.data?.rules ?? [], on)
    if (b.bloque) { notify.fail(`Le ${b.bloque} refuse ${service} : change ce rôle, ou retire-le à ${nom}.`); return null }
    const fait = await executer((async () => {
      for (const id of b.supprimer) await retirerRegle(id)
      if (b.creer && !(on && permission === PLBLS)) await ecrire('POST', '/rules', { subject_kind: 'account', subject_id: sub, permission, resource: '*', effect: b.creer, note: '' })
      return true
    })())
    if (fait && b.creer && on && permission === PLBLS) await donnerEntree(sub, nom)
    else if (fait) notify.ok(`${service} : accès ${on ? 'donné à' : 'retiré à'} ${nom}.`)
  })
  const donnerAcces = () => agir('entree', async () => { if (entree) await accepter(entree); else { await donnerEntree(sub, nom); await aTraiter.relire() } })
  const retirerRole = (l: LiaisonVue) => agir(l.id, () => executer(ecrire('DELETE', `/bindings/${l.id}`), `Rôle ${l.role} retiré.`))
  const retirerException = (r: RegleVue) => agir(r.id, () => executer(retirerRegle(r.id), 'Exception retirée.'))
  async function quitterGroupe(id: string, groupe: string) {
    if (!(await confirmer({ titre: 'Retirer du groupe', message: `Retirer ${nom} du groupe « ${groupe} » ? Tanière ne crée plus de groupes : ce retrait est définitif.`, action: 'Retirer', destructif: true }))) return
    await agir(id, () => executer(ecrire('DELETE', `/groups/${id}/members/${enc(sub)}`), 'Groupe retiré.'))
  }
  async function suspendre(u: AdminUser) {
    if (!u.suspended && !(await confirmer({ titre: 'Suspendre le compte', message: `Suspendre ${nom} ? Plbls lui sera fermé jusqu'à ce que tu rétablisses le compte.`, action: 'Suspendre', destructif: true }))) return
    try {
      await api.suspendUser(u.id, !u.suspended)
      notify.ok(u.suspended ? `Le compte de ${nom} est rétabli.` : `Le compte de ${nom} est suspendu.`)
      trouve = { ...u, suspended: !u.suspended }
      await app.relireGens()
    } catch (e) { notify.error(e, 'Le compte n’a pas changé') }
  }
  async function changerBadge(id: string, on: boolean) {
    if (!compte) return
    try {
      await (on ? api.grantBadge(id, compte.pseudo) : api.revokeBadge(id, compte.pseudo))
      await badges.lire()
    } catch (e) { notify.error(e, 'Le badge n’a pas changé') }
  }
  async function copier(c: CompteResume) {
    const essai = await executer(ecrire<{ bindings: number; rules: number }>('POST', `/accounts/${enc(sub)}/copy`, { from: c.sub, mode: 'ajouter', dry_run: true }))
    if (!essai || !(await confirmer({ titre: 'Copier les droits', message: `Ajouter à ${nom} ce qu'a ${nomPersonne(c)} : ${pluriel(essai.bindings, 'rôle')} et ${pluriel(essai.rules, 'exception')} ?`, action: 'Copier' }))) return
    await agir('copie', () => executer(ecrire('POST', `/accounts/${enc(sub)}/copy`, { from: c.sub, mode: 'ajouter' }), 'Droits copiés.'))
    ajout = ''
  }
  async function toutRetirer() {
    if (!(await confirmer({ titre: 'Tout retirer', message: `Retirer à ${nom} tous ses rôles et toutes ses exceptions ? Il ne restera que ce que donne « Tout le monde ».`, action: 'Tout retirer', destructif: true }))) return
    await agir('tout', () => executer(ecrire('DELETE', `/accounts/${enc(sub)}/grants`), 'Droits retirés.'))
  }
  const menu = (e: MouseEvent) => menuFrom(e.currentTarget as Element, [
    { label: 'Copier les droits d’une autre personne', run: () => { ajout = 'copie' } },
    { label: 'Copier l’identifiant', run: () => void navigator.clipboard.writeText(sub).then(() => notify.ok('Identifiant copié.'), () => notify.fail('Copie impossible.')) },
    { label: 'Tout retirer…', run: () => void toutRetirer(), danger: true, sep: true },
  ])

  completerEntete(() => ({ titre: nom || 'Personne', retour: { label: 'Personnes', href: hrefs.page('personnes') } }))
</script>

<div class="ad-page">
  {#if !detail.data || !catalogue.data || !effectifs.data}
    <Attente erreur={detail.error ?? catalogue.error ?? effectifs.error} reessayer={() => Promise.all([recharger(), catalogue.reload()])} />
  {:else}
    {@const d = detail.data}
    <div class="ad-rang ad-identite">
      <Avatar {nom} userId={compte?.id} taille="lg" />
      <div class="ad-grow">
        <h2 class="ad-phrase">{nom}</h2>
        <p class="ad-doux">{[d.account.email, compte && `inscription le ${new Date(compte.created_at).toLocaleDateString('fr-FR')}`, venue(d.account.last_seen_at)].filter(Boolean).join(' · ')}</p>
      </div>
      <div class="ad-rang">
        {#if compte}
          <a class="plbls-button plbls-button--contour" href="{hrefs.page('contenu', 'messages')}?a={compte.id}"><Icon name="mail" size={16} />Écrire</a>
          {#if compte.suspended}<Bouton onclick={() => suspendre(compte)}>Rétablir le compte</Bouton>
          {:else if !compte.admin}<Bouton variante="contour" danger onclick={() => suspendre(compte)}>Suspendre</Bouton>{/if}
        {/if}
        <BoutonIcone icone="more" label="Autres actions" aria-haspopup="menu" onclick={menu} />
      </div>
    </div>

    {#if !d.account.in_keycloak}<Alerte ton="attention">Ce compte n’existe plus dans Keycloak.</Alerte>{/if}
    {#if compte?.suspended}<Alerte ton="danger" icone="interdit">Compte suspendu : plus rien ne s'ouvre pour {nom}.</Alerte>{/if}
    {#if !dedans}
      <Alerte ton="attention" icone="cadenas" titre="{nom} ne peut pas entrer dans Plbls.">
        {entree ? `Demande reçue le ${quand(entree.created_at)}.` : 'Aucun de ses rôles ne donne l’accès.'}
        {#snippet action()}
          {#if entree}<Bouton variante="contour" disabled={!!occupe} onclick={() => refuser(entree)}>Refuser</Bouton>{/if}
          <Bouton occupe={occupe === 'entree'} onclick={donnerAcces}>Donner l'accès</Bouton>
        {/snippet}
      </Alerte>
    {/if}
    {#each demandes.filter((x) => x !== entree) as x (x.id)}
      <Alerte icone="cadenas" titre="{phraseDemande(x)}.">
        Donner l'accès ouvre ce service, et rien d'autre.
        {#snippet action()}
          <Bouton variante="contour" disabled={!!occupe} onclick={() => refuser(x)}>Refuser</Bouton>
          <Bouton occupe={occupe === x.id} onclick={() => agir(x.id, () => accepter(x))}>Donner l'accès</Bouton>
        {/snippet}
      </Alerte>
    {/each}
    {#if ajout === 'copie'}
      <section class="ad-carte pad ad-col">
        <div class="ad-rang"><h2 class="ad-h ad-grow">Copier les droits de qui ?</h2><BoutonIcone icone="x" label="Fermer" onclick={() => (ajout = '')} /></div>
        <ChoixCompte label="Personne à copier" exclus={[sub]} onPick={copier} />
      </section>
    {/if}

    <div class="ad-duo">
      <div class="ad-pile">
        <section class="ad-col" aria-labelledby="fp-services">
          <h2 class="ad-h" id="fp-services">Ce que cette personne peut utiliser</h2>
          <ul class="ad-carte">
            {#each services as s (s.app.key)}
              <li class="ad-l">
                <span class="t"><b>{s.app.name}</b><small>{sourceDe(s.effectif)}</small></span>
                <Interrupteur aria-label="Accès à {s.app.name}" disabled={!!occupe} bind:checked={() => ouvert(s.effectif), (v) => void changer(s.entree.name, s.app.name, v)}><span class="v-sr">Accès à {s.app.name}</span></Interrupteur>
              </li>
            {/each}
          </ul>
        </section>

        <section class="ad-col" aria-labelledby="fp-roles">
          <h2 class="ad-h" id="fp-roles">Rôles</h2>
          <div class="ad-rang">
            {#each d.bindings as l (l.id)}
              <Puce onretirer={() => void retirerRole(l)} labelRetirer="Retirer le rôle {l.role}">{l.role}{#if l.scope_id}, sur <NomRessource type={l.scope_type} id={l.scope_id} />{/if}{#if l.expires_at}, jusqu'au {quand(l.expires_at)}{/if}</Puce>
            {/each}
            {#each d.groups as g (g.group_id)}<Puce onretirer={() => void quitterGroupe(g.group_id, g.name)} labelRetirer="Retirer du groupe {g.name}">Ancien groupe {g.name}</Puce>{/each}
            <Bouton variante="contour" compact icone="plus" aria-expanded={ajout === 'role'} onclick={() => (ajout = ajout === 'role' ? '' : 'role')}>Donner un rôle</Bouton>
          </div>
          {#if ajout === 'role'}<div class="ad-carte pad perm"><FormLiaison catalogue={catalogue.data} sujet="account" id={sub} onDone={() => { ajout = ''; void recharger() }} /></div>{/if}
        </section>

        <section class="ad-col" aria-labelledby="fp-exceptions">
          <h2 class="ad-h" id="fp-exceptions">Exceptions</h2>
          <div class="ad-rang">
            {#each exceptions as r (r.id)}
              <Puce onretirer={() => void retirerException(r)} labelRetirer="Retirer cette exception">{r.effect === 'allow' ? 'Donné' : 'Refusé'} : {noms.get(r.permission)?.label ?? r.permission}{#if r.resource !== '*'}, sur <NomRessource type={typeDe(noms, r.permission)} id={r.resource} />{/if}{#if r.expires_at}, jusqu'au {quand(r.expires_at)}{/if}</Puce>
            {/each}
            <Bouton variante="contour" compact icone="plus" aria-expanded={ajout === 'exception'} onclick={() => (ajout = ajout === 'exception' ? '' : 'exception')}>Ajouter une exception</Bouton>
          </div>
          {#if ajout === 'exception'}<div class="ad-carte pad perm"><FormRegle catalogue={catalogue.data} sujet="account" id={sub} onDone={() => { ajout = ''; void recharger() }} /></div>{/if}
        </section>

        <section class="ad-col" aria-labelledby="fp-pourquoi">
          <h2 class="ad-h" id="fp-pourquoi">Vérifier un droit</h2>
          <ChampRecherche label="Que veux-tu vérifier ?" placeholder="Écrire, supprimer, inviter…" bind:valeur={cherche} />
          {#if cherche.trim()}
            <ul class="ad-carte">
              {#each tous as e (e.permission)}
                <li class="ad-l"><span class="t"><b>{noms.get(e.permission)?.label ?? e.permission}</b><small>{noms.get(e.permission)?.app ? `${catalogue.data.apps.find((a) => a.key === noms.get(e.permission)?.app)?.name} · ` : ''}{resumeEffectif(e)}</small></span><span class="v-tag {ETATS[e.state].ton}">{ETATS[e.state].label}</span></li>
              {:else}<li class="ad-l ad-doux">Aucun droit ne correspond.</li>{/each}
            </ul>
          {/if}
        </section>
      </div>

      <div class="ad-pile">
        <section class="ad-col" aria-labelledby="fp-stats">
          <h2 class="ad-h" id="fp-stats">Ses statistiques</h2>
          <div class="v-well ad-rang"><p class="v-note ad-grow">Si tu les ouvres, cette personne verra dans Plbls que tu les as consultées.</p><a class="plbls-button plbls-button--contour plbls-button--compact" href={hrefs.statistiques(sub)}>Les ouvrir</a></div>
        </section>
        {#if compte}
          <section class="ad-col" aria-labelledby="fp-badges">
            <h2 class="ad-h" id="fp-badges">Badges</h2>
            {#if badges.data}
              <div class="ad-rang" role="group" aria-label="Badges de cette personne">
                {#each badges.data as b (b.id)}{@const on = miens.includes(b.id)}<button class="v-chip" aria-pressed={on} onclick={() => changerBadge(b.id, !on)}>{b.name}</button>{:else}<p class="v-note">Aucun badge n'existe encore.</p>{/each}
              </div>
            {:else}<Attente erreur={badges.erreur} reessayer={badges.lire} />{/if}
          </section>
        {/if}
        <section class="ad-col" aria-labelledby="fp-historique">
          <h2 class="ad-h" id="fp-historique">Historique</h2>
          {#if !journal.data}<Attente erreur={journal.error} reessayer={journal.reload} />
          {:else if journal.data.length}<ul class="acc-journal">{#each journal.data as l (l.id)}<LigneJournal ligne={l} {noms} />{/each}</ul>
          {:else}<p class="v-note">Aucun changement pour ce compte.</p>{/if}
        </section>
        {#if compte?.admin}<Etiquette>Administre Plbls</Etiquette>{/if}
      </div>
    </div>
  {/if}
</div>
