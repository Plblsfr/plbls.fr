<script lang="ts">
  import { Attente, confirmer, menuFrom, pluriel, Alerte, ChampDate, ChampRecherche, Icon, BoutonIcone, Etiquette, Segments, Bouton } from '@plbls/ui-svelte'
  import { api } from '../../lib/api'
  import { aTraiter, phraseDemande } from '../../lib/atraiter.svelte'
  import type { DemandeAcces } from '../../lib/types'
  import { notify } from '../../lib/ui'
  import {
    charger, compterEffectifs, correspond, ecrire, enc, ETATS, executer, FILTRES_EFFECTIFS, ICONES_ETAT, initiales, libellesPermissions, nomCompte, nomPersonne, origine, quand, rolesQuiDonnent,
    resumeEffectif, teinte, typeDe, venue, versIso,
    type Catalogue, type Compte, type CompteDetail, type Decision, type Detenteur, type EffectifsExpliques, type EntreeJournal, type Explication, type FiltreEffectifs,
    type GroupeResume, type LiaisonVue, type RegleVue,
  } from '../../lib/acces.svelte'
  import ChoixCompte from './ChoixCompte.svelte'
  import ChoixRessource from './ChoixRessource.svelte'
  import FormLiaison from './FormLiaison.svelte'
  import FormRegle from './FormRegle.svelte'
  import LigneJournal from './LigneJournal.svelte'
  import NomRessource from './NomRessource.svelte'

  let { sub, catalogue, onChange, onBack }: { sub: string; catalogue: Catalogue; onChange: () => void; onBack?: () => void } = $props()
  const ENTRER = 'estompe:access'
  type Ajout = 'role' | 'groupe' | 'regle' | 'copie'
  let vue = $state<'droits' | 'historique'>('droits')
  let ajout = $state<Ajout | null>(null)
  let filtre = $state<FiltreEffectifs>('tout')
  let verifier = $state('')
  const detail = charger<CompteDetail>(() => `/accounts/${enc(sub)}`)
  const effectifs = charger<EffectifsExpliques>(() => `/accounts/${enc(sub)}/effective`)
  const journal = charger<EntreeJournal[]>(() => (vue === 'historique' ? `/audit?subject=${enc(sub)}&limit=200` : null))
  const groupes = charger<GroupeResume[]>(() => (ajout === 'groupe' ? '/groups' : null))
  const noms = $derived(libellesPermissions(catalogue))
  const recharger = () => { detail.reload(); effectifs.reload(); onChange() }
  const basculer = (a: Ajout) => (ajout = ajout === a ? null : a)

  const permissions = $derived(effectifs.data?.permissions ?? [])
  const compteurs = $derived(compterEffectifs(permissions))
  const parApp = $derived.by(() => {
    const garde = (e: Explication) => {
      const p = noms.get(e.permission)
      return verifier.trim() ? correspond(verifier, p?.label, p?.description, p?.category, e.permission) : FILTRES_EFFECTIFS[filtre].garde(e)
    }
    const vus = new Set<string>()
    const groupesApp = catalogue.apps.map((a) => ({
      cle: a.key,
      nom: a.name,
      lignes: a.permissions.flatMap((p) => { const e = permissions.find((x) => x.permission === p.name); if (e) vus.add(e.permission); return e && garde(e) ? [e] : [] }),
    }))
    const autres = permissions.filter((e) => !vus.has(e.permission) && garde(e))
    return [...groupesApp, { cle: '', nom: 'Autres', lignes: autres }].filter((g) => g.lignes.length)
  })
  const heritees = $derived(compteurs.tout - compteurs.distingue)

  let ouverte = $state<string | null>(null)
  let essaiRes = $state<{ id: string; name: string } | null>(null)
  let decision = $state.raw<Decision | null>(null)
  const simuler = async (permission: string, resource: string | null) => {
    decision = null
    const d = await executer(ecrire<Decision>('POST', '/simulate', { sub, permission, resource }))
    if (ouverte === permission) decision = d
  }
  const pourquoi = (e: Explication) => {
    essaiRes = null
    decision = null
    ouverte = ouverte === e.permission ? null : e.permission
    if (ouverte) void simuler(e.permission, null)
  }

  const detenteurs = charger<Detenteur[]>(() => {
    const e = permissions.find((x) => x.permission === ouverte)
    return e?.state === 'non_defini' ? `/permissions/${enc(e.permission)}/holders` : null
  })
  const donneurs = $derived(rolesQuiDonnent(detenteurs.data ?? []))
  const enumerer = (l: string[]) => new Intl.ListFormat('fr').format(l)
  const donnerDroit = async (permission: string) => {
    const fait = await executer(ecrire('POST', '/rules', { subject_kind: 'account', subject_id: sub, permission, resource: '*', effect: 'allow', note: '' }), 'Droit donné')
    if (fait !== null) recharger()
    return fait !== null
  }
  const donnerRole = async (r: { id: string; nom: string }) => {
    if (!(await confirmer({ titre: `Donner le rôle « ${r.nom} »`, message: `${nom} aura tous les droits de ce rôle, pas seulement celui-ci.`, action: 'Donner le rôle' }))) return
    if ((await executer(ecrire('POST', '/bindings', { role_id: r.id, subject_kind: 'account', subject_id: sub }), 'Rôle donné')) !== null) recharger()
  }

  const entre = $derived(!effectifs.data || ['autorise', 'partiel'].includes(permissions.find((e) => e.permission === ENTRER)?.state ?? ''))
  const demandes = $derived(aTraiter.attentes.demandes.filter((x) => x.sub === sub))
  const nom = $derived(detail.data?.account.display_name || demandes[0]?.name || (detail.data ? nomPersonne(detail.data.account) : ''))
  const demandeEntree = $derived(demandes.find((x) => x.permission === ENTRER))
  let accesDonne = $state(false)
  let occupe = $state(false)
  const agir = async (f: () => Promise<unknown>) => { occupe = true; try { await f() } finally { occupe = false } }
  const donnerAcces = () => agir(async () => {
    const r = await executer(ecrire<{ can_enter: boolean }>('POST', `/accounts/${enc(sub)}/access`))
    if (!r) return
    accesDonne = r.can_enter
    if (!r.can_enter) notify.fail(`Un refus empêche encore ${nom} d'entrer. Retire-le dans « D'où viennent ses droits ».`)
    recharger()
    void aTraiter.relire()
  })
  const refuserDemande = (d: DemandeAcces) => agir(async () => {
    if ((await executer(api.refuseAccess(d.id), 'Demande refusée')) !== null) await aTraiter.relire()
  })
  const accepterDemande = (d: DemandeAcces) => agir(async () => { if (await donnerDroit(d.permission)) await aTraiter.relire() })

  let source = $state<Compte | null>(null)
  let mode = $state<'ajouter' | 'remplacer'>('ajouter')
  const copier = async () => {
    if (!source) return
    const essai = await executer(ecrire<{ bindings: number; groups: number; rules: number; removed: number }>('POST', `/accounts/${enc(sub)}/copy`, { from: source.sub, mode, dry_run: true }))
    if (!essai) return
    const msg = `Ce qui sera copié depuis ${nomCompte(source)} : ${pluriel(essai.bindings, 'rôle')}, ${pluriel(essai.groups, 'groupe')} et ${pluriel(essai.rules, 'droit à part', 'droits à part')}.${mode === 'remplacer' ? ` Ce qu’il a aujourd’hui sera d’abord retiré (${pluriel(essai.removed, 'élément')}).` : ''}`
    if (!(await confirmer({ titre: 'Copier les droits', message: msg, action: 'Copier', destructif: mode === 'remplacer' }))) return
    if ((await executer(ecrire('POST', `/accounts/${enc(sub)}/copy`, { from: source.sub, mode }), 'Droits copiés')) !== null) { source = null; ajout = null; recharger() }
  }
  const purger = async () => {
    if (!(await confirmer({ titre: 'Retirer tous les droits', message: `Retirer à ${nomCompte(detail.data?.account, sub)} tous ses rôles, ses groupes et ses droits à part ? Il gardera ce que donne « Tout le monde ».`, action: 'Tout retirer', destructif: true }))) return
    if ((await executer(ecrire('DELETE', `/accounts/${enc(sub)}/grants`), 'Droits retirés')) !== null) recharger()
  }
  const quitterGroupe = async (gid: string, nom: string) => {
    if (!(await confirmer({ titre: 'Retirer du groupe', message: `Retirer cette personne du groupe « ${nom} » ?`, action: 'Retirer', destructif: true }))) return
    if ((await executer(ecrire('DELETE', `/groups/${gid}/members/${enc(sub)}`), 'Retiré du groupe')) !== null) recharger()
  }
  const retirerRole = async (l: LiaisonVue) => {
    if (!(await confirmer({ titre: 'Retirer le rôle', message: `Retirer le rôle « ${l.role} » à ce compte ?`, action: 'Retirer', destructif: true }))) return
    if ((await executer(ecrire('DELETE', `/bindings/${l.id}`), 'Rôle retiré')) !== null) recharger()
  }
  const supprimerRegle = async (r: RegleVue) => {
    const nom = noms.get(r.permission)?.label ?? r.permission
    const accord = r.effect === 'allow'
    if (!(await confirmer({ titre: accord ? 'Retirer ce droit à part' : 'Lever ce refus', message: `${accord ? 'Retirer' : 'Lever le refus de'} « ${nom} » ?`, action: accord ? 'Retirer' : 'Lever', destructif: true }))) return
    if ((await executer(ecrire('DELETE', `/rules/${r.id}`), 'Droit à part retiré')) !== null) recharger()
  }
  let groupeChoisi = $state('')
  let groupeExpire = $state('')
  const rejoindre = async () => {
    if ((await executer(ecrire('PUT', `/groups/${groupeChoisi}/members/${enc(sub)}`, { expires_at: versIso(groupeExpire) }), 'Ajouté au groupe')) !== null) { groupeChoisi = ''; groupeExpire = ''; ajout = null; recharger() }
  }
  const amener = (el: HTMLElement) => {
    el.querySelector<HTMLElement>('select, input')?.focus({ preventScroll: true })
    el.scrollIntoView?.({ block: 'nearest' })
  }
  const copierIdentifiant = () => navigator.clipboard.writeText(sub).then(() => notify.ok('Identifiant copié.'), () => notify.fail('Copie impossible.'))
  const menu = (e: MouseEvent) => menuFrom(e.currentTarget as Element, [
    { label: "Copier l'identifiant", run: () => void copierIdentifiant() },
    { label: 'Tout retirer…', run: () => void purger(), danger: true, sep: true },
  ])
</script>

<section class="v-card perm-carte acc-fiche">
  {#if detail.data === null}
    <Attente erreur={detail.error} reessayer={detail.reload} />
  {:else}
    {@const c = detail.data.account}
    {@const d = detail.data}
    <header class="acc-tete">
      {#if onBack}<BoutonIcone icone="gauche" label="Retour aux utilisateurs" class="acc-retour" onclick={onBack} />{/if}
      <span class="acc-av acc-av--grand acc-av--{teinte(c.sub)}" aria-hidden="true">{initiales(c)}</span>
      <div class="acc-tete-t">
        <h2 class="perm-t">{nom}</h2>
        <p class="v-note">{c.display_name && c.email ? `${c.email} · ` : ''}{venue(c.last_seen_at)}{#if !c.in_keycloak}{' '}· <Etiquette ton="danger">n’a plus de compte plbls.fr</Etiquette>{/if}</p>
      </div>
      <div class="acc-tete-a">
        <Bouton variante="contour" compact aria-expanded={ajout === 'copie'} onclick={() => basculer('copie')}>Copier les droits d’une autre personne</Bouton>
        <Bouton variante="lien" compact aria-pressed={vue === 'historique'} onclick={() => (vue = vue === 'historique' ? 'droits' : 'historique')}>{vue === 'historique' ? 'Revenir aux droits' : 'Historique'}</Bouton>
        <BoutonIcone icone="more" label="Autres actions" aria-haspopup="menu" onclick={menu} />
      </div>
    </header>

    {#if accesDonne && entre}
      <Alerte ton="ok">Accès donné. {nom} peut entrer.</Alerte>
    {:else if !entre}
      <Alerte ton="attention" class="acc-demande" titre="{nom} ne peut pas entrer dans Plbls.">
        Donner l'accès ajoute les rôles «&nbsp;Messagerie&nbsp;» et «&nbsp;Membre complet&nbsp;».
        {#snippet action()}
          <Bouton {occupe} onclick={donnerAcces}>Donner l'accès</Bouton>
          {#if demandeEntree}<Bouton variante="contour" disabled={occupe} onclick={() => refuserDemande(demandeEntree)}>Refuser</Bouton>{/if}
          <Bouton variante="lien" onclick={() => { vue = 'droits'; ajout = 'role' }}>Choisir un autre rôle</Bouton>
        {/snippet}
      </Alerte>
    {/if}
    {#each demandes.filter((x) => x.permission !== ENTRER) as x (x.id)}
      <Alerte class="acc-demande" titre="{phraseDemande(x)}.">
        Donner l'accès ouvre ce service, et rien d'autre.
        {#snippet action()}
          <Bouton {occupe} onclick={() => accepterDemande(x)}>Donner l'accès</Bouton>
          <Bouton variante="contour" disabled={occupe} onclick={() => refuserDemande(x)}>Refuser</Bouton>
        {/snippet}
      </Alerte>
    {/each}

    {#if ajout === 'copie'}
      <div class="v-well acc-ajout-zone" {@attach amener}>
        <h3 class="acc-sur">Copier les droits d’une autre personne</h3>
        {#if source}
          <form class="perm-form" onsubmit={(e) => { e.preventDefault(); void copier() }}>
            <p class="perm-en-ligne">Depuis <b>{nomCompte(source)}</b><Bouton variante="lien" compact onclick={() => (source = null)}>Changer</Bouton></p>
            <div class="plbls-field">
              <label class="plbls-field__label" for="acc-copie-mode">Mode</label>
              <select class="plbls-select" id="acc-copie-mode" bind:value={mode}><option value="ajouter">Ajouter à l'existant</option><option value="remplacer">Remplacer l'existant</option></select>
            </div>
            <Bouton type="submit">Copier…</Bouton>
          </form>
        {:else}
          <ChoixCompte id="acc-copie" label="Personne à copier" onPick={(x) => (source = x.sub === sub ? null : x)} />
        {/if}
      </div>
    {/if}

    {#if vue === 'historique'}
      <h3 class="perm-t2">Historique</h3>
      {#if journal.data === null}<Attente erreur={journal.error} reessayer={journal.reload} />
      {:else if journal.data.length === 0}<p class="v-note">Aucune modification pour ce compte.</p>
      {:else}<ul class="acc-journal">{#each journal.data as l (l.id)}<LigneJournal ligne={l} {noms} />{/each}</ul>{/if}
    {:else}
      <section class="v-well acc-origines" aria-labelledby="acc-origines-t">
        <h3 class="acc-sur" id="acc-origines-t">D'où viennent ses droits</h3>
        <ul class="acc-puces-l">
          <li class="acc-puce acc-puce--base">Tout le monde</li>
          {#each d.bindings as l (l.id)}
            <li class="acc-puce acc-puce--role"><span class="acc-puce-k">rôle</span><b>{l.role}</b>{#if l.scope_id}<span class="acc-puce-k">sur <NomRessource type={l.scope_type} id={l.scope_id} /></span>{/if}{#if l.expires_at}<span class="acc-puce-k">jusqu'au {quand(l.expires_at)}</span>{/if}<button class="acc-puce-x" aria-label="Retirer le rôle {l.role}" onclick={() => retirerRole(l)}><Icon name="x" size={12} /></button></li>
          {/each}
          {#each d.groups as g (g.group_id)}
            <li class="acc-puce acc-puce--groupe"><span class="acc-puce-k">groupe</span><b>{g.name}</b>{#if g.expires_at}<span class="acc-puce-k">jusqu'au {quand(g.expires_at)}</span>{/if}<button class="acc-puce-x" aria-label="Retirer du groupe {g.name}" onclick={() => quitterGroupe(g.group_id, g.name)}><Icon name="x" size={12} /></button></li>
          {/each}
          {#each d.group_bindings as l (l.id)}
            <li class="acc-puce acc-puce--herite" title="Hérité du groupe : se règle dans l'onglet Groupes"><span class="acc-puce-k">rôle</span><b>{l.role}</b><span class="acc-puce-k">via {l.subject_label ?? 'un groupe'}</span></li>
          {/each}
          {#each d.rules as r (r.id)}
            <li class="acc-puce" class:acc-puce--refus={r.effect === 'deny'} class:acc-puce--accord={r.effect === 'allow'} class:acc-obsolete={r.obsolete} title={r.note || undefined}><span class="acc-puce-k">{r.effect === 'allow' ? 'donné à part' : 'refusé à part'}</span><b>{noms.get(r.permission)?.label ?? r.permission}</b>{#if r.resource !== '*'}<span class="acc-puce-k">sur <NomRessource type={typeDe(noms, r.permission)} id={r.resource} /></span>{/if}{#if r.expires_at}<span class="acc-puce-k">jusqu'au {quand(r.expires_at)}</span>{/if}<button class="acc-puce-x" aria-label="Retirer le droit à part {noms.get(r.permission)?.label ?? r.permission}" onclick={() => supprimerRegle(r)}><Icon name="x" size={12} /></button></li>
          {/each}
          <li><button class="acc-plus" aria-expanded={ajout === 'role'} onclick={() => basculer('role')}>+ Rôle</button></li>
          <li><button class="acc-plus" aria-expanded={ajout === 'groupe'} onclick={() => basculer('groupe')}>+ Groupe</button></li>
          <li><button class="acc-plus" aria-expanded={ajout === 'regle'} onclick={() => basculer('regle')}>+ Un droit à part</button></li>
        </ul>
        {#if ajout === 'role'}
          <div {@attach amener}><FormLiaison {catalogue} sujet="account" id={sub} onDone={() => { ajout = null; recharger() }} /></div>
        {:else if ajout === 'groupe'}
          {#if groupes.data === null}<Attente erreur={groupes.error} reessayer={groupes.reload} />
          {:else}
            {@const libres = groupes.data.filter((g) => !d.groups.some((x) => x.group_id === g.id))}
            {#if libres.length === 0}<p class="v-note">Aucun autre groupe : ils se créent dans l'onglet Groupes.</p>
            {:else}
              <form class="perm-form" {@attach amener} onsubmit={(e) => { e.preventDefault(); void rejoindre() }}>
                <div class="plbls-field"><label class="plbls-field__label" for="acc-gr">Groupe</label><select class="plbls-select" id="acc-gr" bind:value={groupeChoisi} required><option value="">Choisir…</option>{#each libres as g (g.id)}<option value={g.id}>{g.name}</option>{/each}</select></div>
                <div class="plbls-field"><label class="plbls-field__label" for="acc-gr-x">Jusqu'au (facultatif)</label><ChampDate id="acc-gr-x" type="datetime-local" bind:value={groupeExpire} /></div>
                <Bouton type="submit" disabled={!groupeChoisi}>Ajouter au groupe</Bouton>
              </form>
            {/if}
          {/if}
        {:else if ajout === 'regle'}
          <div {@attach amener}><FormRegle {catalogue} sujet="account" id={sub} onDone={() => { ajout = null; recharger() }} /></div>
        {/if}
      </section>

      <div class="acc-barre-f">
        <h3 class="perm-t2">Ses droits</h3>
        {#if effectifs.data}
          <ChampRecherche class="acc-verifier" label="Que veux-tu vérifier ?" placeholder="Que veux-tu vérifier ?" bind:valeur={verifier} />
          <Segments class="acc-filtres" label="Filtrer les droits" bind:valeur={filtre} options={(Object.keys(FILTRES_EFFECTIFS) as FiltreEffectifs[]).map((v) => ({ valeur: v, label: FILTRES_EFFECTIFS[v].label, compte: compteurs[v] }))} />
        {/if}
      </div>
      {#if effectifs.data === null}
        <Attente erreur={effectifs.error} reessayer={effectifs.reload} />
      {:else}
        {#each parApp as g (g.cle)}
          <h4 class="acc-sur">{g.nom}</h4>
          <ul class="acc-droits">
            {#each g.lignes as e (e.permission)}
              {@const p = noms.get(e.permission)}
              {@const type = typeDe(noms, e.permission)}
              <li class="acc-droit" class:ouvert={ouverte === e.permission}>
                <div class="acc-droit-l">
                  <span class="acc-droit-n"><b>{p?.label ?? e.permission}</b></span>
                  <span class="acc-etat v-tag {ETATS[e.state].ton}"><Icon name={ICONES_ETAT[e.state]} size={12} />{ETATS[e.state].label}</span>
                  <span class="acc-droit-p">
                    {#if e.state === 'partiel'}
                      {#if e.allow.includes('*')}autorisé partout{:else}autorisé sur {#each e.allow as id, i (id)}{i ? ', ' : ''}<b><NomRessource {type} {id} /></b>{/each}{/if}{#if e.deny.length}, sauf sur {#each e.deny as id, i (id)}{i ? ', ' : ''}<b><NomRessource {type} {id} /></b>{/each}{/if}
                    {:else}{resumeEffectif(e)}{/if}
                  </span>
                  <button class="acc-lien acc-pourquoi" aria-expanded={ouverte === e.permission} onclick={() => pourquoi(e)}>{ouverte === e.permission ? 'Fermer' : 'Pourquoi ?'}</button>
                </div>
                {#if ouverte === e.permission}
                  <div class="acc-pourquoi-z">
                    <ol class="acc-chaine">
                      {#each e.rules as r (r.rule_id + r.resource + origine(r.source))}
                        <li><span class="acc-effet" class:refus={r.effect === 'deny'}>{r.effect === 'allow' ? 'accorde' : 'refuse'}</span><span>{origine(r.source)} · {#if r.resource === '*'}partout{:else}sur <b><NomRessource {type} id={r.resource} /></b>{/if}{r.expires_at ? ` · jusqu'au ${quand(r.expires_at)}` : ''}</span></li>
                      {:else}
                        <li><span>Refusé : aucun de ses rôles ne le donne.{#if donneurs.length}{' '}{donneurs.length > 1 ? 'Les rôles' : 'Le rôle'} {enumerer(donneurs.map((r) => `« ${r.nom} »`))} {donneurs.length > 1 ? 'le donnent' : 'le donne'}.{:else if detenteurs.data}{' '}Aucun rôle ne le donne pour l'instant.{/if}</span></li>
                      {/each}
                      {#if e.state === 'non_defini'}
                        <li class="acc-donner">
                          <Bouton compact onclick={() => donnerDroit(e.permission)}>Donner ce droit seulement</Bouton>
                          {#each donneurs as r (r.id)}<Bouton variante="contour" compact onclick={() => donnerRole(r)}>Donner le rôle {r.nom}</Bouton>{/each}
                        </li>
                      {:else}
                        <li class="v-note">Un refus l'emporte toujours, d'où qu'il vienne. Pour le lever, retire-le.</li>
                      {/if}
                      <li class="v-note">Nom technique : <span class="v-mono">{e.permission}</span></li>
                    </ol>
                    {#if type || e.rules.length}<div class="acc-essai">
                      {#if type}
                        <div class="plbls-field">
                          <label class="plbls-field__label" for="acc-essai-r">Tester sur une ressource</label>
                          {#if essaiRes}<p class="perm-en-ligne"><b>{essaiRes.name}</b><Bouton variante="lien" compact onclick={() => { essaiRes = null; void simuler(e.permission, null) }}>Partout</Bouton></p>
                          {:else}<ChoixRessource id="acc-essai-r" {type} onPick={(r) => { essaiRes = r; void simuler(e.permission, r.id) }} />{/if}
                        </div>
                      {/if}
                      {#if decision}
                        <p class="acc-verdict" class:refus={!decision.allowed} role="status"><Icon name={decision.allowed ? 'ok' : 'x'} size={16} /><b>{decision.allowed ? 'Autorisé' : 'Refusé'} {essaiRes ? `sur ${essaiRes.name}` : type ? 'sans ressource précise' : ''}</b></p>
                        <p class="v-note">{decision.reason}</p>
                      {/if}
                    </div>{/if}
                  </div>
                {/if}
              </li>
            {/each}
          </ul>
        {:else}
          <p class="v-note">{verifier.trim() ? 'Aucun droit ne correspond.' : filtre === 'distingue' ? 'Rien ne le distingue : il a exactement ce que donne « Tout le monde ».' : 'Aucun droit ici.'}</p>
        {/each}
        {#if filtre === 'distingue' && !verifier.trim() && heritees > 0}
          <Bouton variante="discret" compact class="acc-heritees" onclick={() => (filtre = 'tout')}>Afficher les {heritees} autres droits</Bouton>
        {/if}
      {/if}
    {/if}
  {/if}
</section>
