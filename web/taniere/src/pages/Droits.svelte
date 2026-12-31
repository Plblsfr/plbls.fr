<script lang="ts">
  import { Alerte, Attente, BarreActions, Bouton, confirmer, fermableParRetour, garder, Icon, Interrupteur, pluriel, Puce, saisir } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import ChoixCompte from '../components/acces/ChoixCompte.svelte'
  import NomRessource from '../components/acces/NomRessource.svelte'
  import { charger, ecrire, executer, libellesPermissions, quand, typeDe, type Catalogue, type CompteResume, type LiaisonVue, type RegleSaisie, type RoleDetail, type RoleResume } from '../lib/acces.svelte'
  import { cocher, cocherService, donne, memesRegles, permissionsDe, servicesDe } from '../lib/droits'
  import { hrefs, router } from '../lib/route.svelte'
  import { logo } from '../lib/services'

  const catalogue = charger<Catalogue>(() => '/catalog')
  const roles = charger<RoleResume[]>(() => '/roles')
  const choisi = $derived(router.parametre('role') || roles.data?.[0]?.id || '')
  const role = charger<RoleDetail>(() => (choisi ? `/roles/${choisi}` : null))
  const noms = $derived(libellesPermissions(catalogue.data))

  let nom = $state('')
  let description = $state('')
  let regles = $state.raw<RegleSaisie[]>([])
  let depart = $state.raw<RegleSaisie[]>([])
  let ajoute = $state(false)
  let enregistre = $state(false)
  let rempli = ''
  const vu = $derived(role.data?.id === choisi ? role.data : null)
  const modifie = $derived(!!vu && (nom !== vu.name || description !== vu.description || !memesRegles(regles, depart)))
  const services = $derived(servicesDe(catalogue.data?.apps ?? []))
  const obsoletes = $derived((catalogue.data?.apps ?? []).flatMap((a) => a.permissions).filter((p) => p.obsolete_at).length)
  const autresRegles = (cle: string) => regles.filter((r) => noms.get(r.permission)?.app === cle && (r.resource !== '*' || r.effect === 'deny'))
  const combien = (r: RoleResume) => (r.system === 'tout-le-monde' ? 'Chaque compte' : pluriel(r.accounts_count, 'personne'))

  function remplir(r: RoleDetail) {
    rempli = r.id
    nom = r.name
    description = r.description
    depart = regles = r.rules.map(({ permission, resource, effect }) => ({ permission, resource, effect }))
    ajoute = false
  }
  $effect(() => { const r = vu; if (r) untrack(() => { if (rempli !== r.id) remplir(r) }) })

  async function enregistrer() {
    enregistre = true
    const r = await executer(ecrire<RoleDetail>('PUT', `/roles/${choisi}`, { name: nom, description, rules: regles }), 'Rôle enregistré.')
    enregistre = false
    if (!r) return false
    await role.reload()
    if (role.data) remplir(role.data)
    void roles.reload()
    return true
  }
  const abandonner = () => { if (vu) remplir(vu) }
  async function quitter() {
    if (!modifie) return true
    const ok = await garder(`Le rôle « ${vu?.name} » a été modifié.`, enregistrer)
    if (ok && modifie) abandonner()
    return ok
  }
  function retenir(e: MouseEvent) {
    const lien = (e.target as Element | null)?.closest?.<HTMLAnchorElement>('a[href^="#/"]')
    if (!lien || !modifie || e.ctrlKey || e.metaKey || e.shiftKey) return
    e.preventDefault()
    e.stopPropagation()
    void quitter().then((ok) => { if (ok) router.go(lien.getAttribute('href')!) })
  }
  $effect(() => (modifie ? fermableParRetour(() => void quitter().then((ok) => { if (ok) history.back() })) : undefined))

  async function creer() {
    if (!(await quitter())) return
    const n = await saisir({ titre: 'Nouveau rôle', message: '', action: 'Créer', saisie: { label: 'Nom du rôle' } })
    if (!n?.trim()) return
    const r = await executer(ecrire<RoleDetail>('POST', '/roles', { name: n.trim(), rules: [] }), 'Rôle créé.')
    if (r) { await roles.reload(); router.go(hrefs.role(r.id)) }
  }
  async function supprimer(r: RoleDetail) {
    const porteurs = r.bindings.length ? `Il sera retiré à ${pluriel(r.bindings.length, 'personne')}.` : 'Aucune personne ne le porte.'
    if (!(await confirmer({ titre: 'Supprimer le rôle', message: `Supprimer « ${r.name} » ? ${porteurs}`, action: 'Supprimer', destructif: true }))) return
    if ((await executer(ecrire('DELETE', `/roles/${r.id}`), 'Rôle supprimé.')) === null) return
    abandonner()
    router.remplacer(hrefs.role())
    await roles.reload()
  }
  async function retirer(l: LiaisonVue) {
    if ((await executer(ecrire('DELETE', `/bindings/${l.id}`), `Rôle retiré à ${l.subject_label ?? 'cette personne'}.`)) !== null) { void role.reload(); void roles.reload() }
  }
  async function donner(c: CompteResume) {
    if ((await executer(ecrire('POST', '/bindings', { role_id: choisi, subject_kind: 'account', subject_id: c.sub, scope_type: null, scope_id: null, expires_at: null }), 'Rôle donné.')) !== null) { ajoute = false; void role.reload(); void roles.reload() }
  }
  async function nettoyer() {
    if (!(await quitter())) return
    if (!(await confirmer({ titre: 'Effacer les anciennes permissions', message: `${pluriel(obsoletes, 'permission')} ne ${obsoletes > 1 ? 'servent' : 'sert'} plus à aucun service. Les effacer, avec les réglages qui en parlaient ?`, action: 'Effacer', destructif: true }))) return
    if ((await executer(ecrire('POST', '/permissions/purge-obsolete'), 'Anciennes permissions effacées.')) !== null) { await Promise.all([catalogue.reload(), role.reload()]); abandonner() }
  }
  const retirerRegle = (r: RegleSaisie) => { regles = regles.filter((x) => x !== r) }
</script>

<svelte:window onclickcapture={retenir} onbeforeunload={(e) => { if (modifie) e.preventDefault() }} />

<div class="ad-page">
  {#if !catalogue.data || !roles.data}
    <Attente erreur={catalogue.error ?? roles.error} reessayer={() => Promise.all([catalogue.reload(), roles.reload()])} />
  {:else}
    {#if obsoletes}<Alerte icone="corbeille">{pluriel(obsoletes, 'ancienne permission', 'anciennes permissions')} ne {obsoletes > 1 ? 'servent' : 'sert'} plus.{#snippet action()}<Bouton variante="contour" compact onclick={nettoyer}>Effacer</Bouton>{/snippet}</Alerte>{/if}
    <div class="ad-deux">
      <div class="ad-col">
        <nav class="ad-carte ad-roles" aria-label="Rôles">
          {#each roles.data as r (r.id)}<a class="ad-l b" class:sel={r.id === choisi} aria-current={r.id === choisi ? 'page' : undefined} href={hrefs.role(r.id)}><span class="t"><b>{r.name}</b><small>{combien(r)}</small></span></a>{/each}
        </nav>
        <Bouton variante="contour" icone="plus" onclick={creer}>Nouveau rôle</Bouton>
      </div>
      {#if !vu}<Attente erreur={role.error} reessayer={role.reload} />
      {:else}
        <div class="ad-pile">
          <div class="ad-rang ad-bas">
            <label class="ad-champ ad-grow"><span class="v-lbl">Nom du rôle</span><input class="plbls-input" bind:value={nom} disabled={!!vu.system} maxlength="80" /></label>
            <label class="ad-champ ad-grow"><span class="v-lbl">À quoi il sert</span><input class="plbls-input" bind:value={description} maxlength="300" /></label>
            {#if !vu.system}<Bouton variante="discret" danger onclick={() => supprimer(vu)}>Supprimer</Bouton>{/if}
          </div>
          <section class="ad-col" aria-labelledby="dr-qui">
            <h2 class="ad-h" id="dr-qui">Qui le porte</h2>
            {#if vu.system === 'tout-le-monde'}<p class="v-note">Chaque compte de plbls.fr, d'office. Ce que tu coches ici s'ouvre à tout le monde.</p>
            {:else}
              <div class="ad-rang">
                {#each vu.bindings as l (l.id)}
                  <Puce onretirer={() => void retirer(l)} labelRetirer="Retirer ce rôle à {l.subject_label ?? l.subject_id}">{l.subject_kind === 'group' ? 'Ancien groupe ' : ''}{l.subject_label ?? l.subject_id}{#if l.scope_id}, sur <NomRessource type={l.scope_type} id={l.scope_id} />{/if}{#if l.expires_at}, jusqu'au {quand(l.expires_at)}{/if}</Puce>
                {/each}
                <Bouton variante="contour" compact icone="plus" aria-expanded={ajoute} onclick={() => (ajoute = !ajoute)}>Ajouter une personne</Bouton>
              </div>
              {#if ajoute}<div class="ad-carte pad"><ChoixCompte label="Donner ce rôle à" exclus={vu.bindings.map((l) => l.subject_id)} onPick={donner} /></div>{/if}
            {/if}
          </section>
          <section class="ad-col" aria-labelledby="dr-donne">
            <h2 class="ad-h" id="dr-donne">Ce qu'il donne</h2>
            <div class="ad-svcs">
              {#each services as s (s.app.key)}
                {@const on = donne(regles, s.entree.name)}
                {@const details = permissionsDe(s.app).filter((p) => p !== s.entree)}
                {@const autres = autresRegles(s.app.key)}
                <div class="ad-svc" class:on>
                  <Interrupteur texteAvant bind:checked={() => on, (v) => { regles = cocherService(regles, s.app, v) }}><span class="ad-svc-n"><Icon name={logo(s.app.name)} size={24} /><b>{s.app.name}</b></span></Interrupteur>
                  {#if on || details.some((p) => donne(regles, p.name))}
                    <div class="ds">
                      {#each [...new Set(details.map((p) => p.category))] as c (c)}
                        {#if c}<h3>{c}</h3>{/if}
                        {#each details.filter((p) => p.category === c) as p (p.name)}
                          <label class="d" title={p.description || undefined}><input type="checkbox" checked={donne(regles, p.name)} onchange={(e) => { regles = cocher(regles, p.name, e.currentTarget.checked) }} />{p.label}</label>
                        {/each}
                      {/each}
                    </div>
                  {/if}
                  {#if autres.length}
                    <div class="ad-rang">{#each autres as r (r)}<Puce onretirer={() => retirerRegle(r)} labelRetirer="Retirer cette règle">{r.effect === 'deny' ? 'Refusé' : 'Donné'} : {noms.get(r.permission)?.label ?? r.permission}{#if r.resource !== '*'}, sur <NomRessource type={typeDe(noms, r.permission)} id={r.resource} />{/if}</Puce>{/each}</div>
                  {/if}
                </div>
              {/each}
            </div>
          </section>
          {#if modifie}
            <BarreActions message="Tu as des changements pas enregistrés.">
              <Bouton variante="contour" disabled={enregistre} onclick={abandonner}>Annuler</Bouton>
              <Bouton occupe={enregistre} disabled={!nom.trim()} onclick={enregistrer}>Enregistrer</Bouton>
            </BarreActions>
          {/if}
        </div>
      {/if}
    </div>
  {/if}
</div>
