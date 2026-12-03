<script lang="ts">
  import { tick, untrack } from 'svelte'
  import Icon from './Icon.svelte'
  import Loader from './Loader.svelte'
  import Modal from './Modal.svelte'
  import { confirmer, hrefs, notify, router } from './hote'
  import {
    COMMUN, CLE_VALIDE, aImporter, changementInfo, choixApercu, clesHeritables, heritagesDuService, heritiersDeLaCle, operationsHeritage, decisionParDefaut, detailApercu, detailChangement, lignesDeLaPortee, nomPortee, operationRetrait, operationsDeLigne,
    peutReveler, quaiApi, resumeBrouillon, statutApercu, type Apercu, type Brouillon, type CleHeritable, type Coffre, type Decision, type DroitsQuai, type Ligne, type Operation, type Portee, type Recherche,
  } from './quai'

  let { portee, droits }: { portee?: string; droits: DroitsQuai } = $props()

  const scope = $derived(portee || COMMUN)
  let coffre = $state.raw<Coffre | null>(null)
  let detail = $state.raw<Portee | null>(null)
  let brouillon = $state.raw<Brouillon | null>(null)
  let failed = $state(false)
  let lignes = $state<Ligne[]>([])
  let origines = new Map<string, Ligne>()
  let saisies = $state<Record<string, boolean>>({})
  let vus = $state<Record<string, boolean>>({})
  let mode = $state<'lignes' | 'texte'>('lignes')
  let texte = $state('')
  let detecter = $state(true)
  let apercu = $state.raw<Apercu | null>(null)
  let decisions = $state<Record<string, Decision>>({})
  let q = $state('')
  let recherche = $state.raw<Recherche | null>(null)
  let redeployer = $state(true)
  let revue = $state(false)
  let busy = $state(false)
  let compteur = 0
  let file: Promise<unknown> = Promise.resolve()
  let table = $state<HTMLElement>()
  let choixHeritage = $state<{ cles: CleHeritable[]; coches: Record<string, boolean> } | null>(null)
  let choixHeritiers = $state<{ cle: string; avant: Set<string>; coches: Record<string, boolean> } | null>(null)

  const resume = $derived(resumeBrouillon(brouillon))
  const heritees = $derived(detail?.inherited.filter((h) => !h.overridden).length ?? 0)
  const nbImport = $derived(aImporter(apercu, decisions))
  const services = $derived((coffre?.scopes ?? []).filter((s) => s.kind === 'service' && s.service_exists).map((s) => s.scope))
  const nbHeritage = $derived(choixHeritage ? Object.values(choixHeritage.coches).filter(Boolean).length : 0)
  const opsHeritiers = $derived(choixHeritiers ? operationsHeritage(choixHeritiers.cle, choixHeritiers.avant, new Set(Object.keys(choixHeritiers.coches).filter((s) => choixHeritiers?.coches[s]))) : [])

  function changementsDe(s: string) {
    return brouillon?.scopes.find((p) => p.scope === s)?.changes ?? []
  }

  function heritiers(l: Ligne) {
    return heritiersDeLaCle(l.cle, detail?.entries.find((e) => e.key === l.cle), brouillon)
  }

  async function ouvrirHeritage() {
    if (!detail) return
    try {
      const commun = await quaiApi.portee(COMMUN)
      const cles = clesHeritables(lignesDeLaPortee(commun, changementsDe(COMMUN)), heritagesDuService(detail, changementsDe(scope)), lignes)
      choixHeritage = { cles, coches: {} }
    } catch (e) { notify.error(e, 'Les clés communes n’ont pas pu être lues') }
  }

  function heriter() {
    if (!choixHeritage) return
    const ops: Operation[] = choixHeritage.cles.filter((c) => choixHeritage?.coches[c.cle]).map((c) => ({ op: 'inherit', scope, key: c.cle }))
    choixHeritage = null
    if (ops.length) void envoyer(ops)
  }

  function ouvrirHeritiers(l: Ligne) {
    const avant = heritiers(l)
    choixHeritiers = { cle: l.cle, avant, coches: Object.fromEntries(services.map((s) => [s, avant.has(s)])) }
  }

  function enregistrerHeritiers() {
    const ops = opsHeritiers
    choixHeritiers = null
    if (ops.length) void envoyer(ops)
  }

  async function chargerResume() {
    try { coffre = await quaiApi.coffre() } catch (e) { notify.error(e, 'Le coffre est indisponible') }
  }

  function reconstruire(exclu = '') {
    if (!detail) return
    const changements = brouillon?.scopes.find((s) => s.scope === detail?.scope)?.changes ?? []
    const base = lignesDeLaPortee(detail, changements)
    const sales = new Map(lignes.filter((l) => {
      const o = origines.get(l.id)
      return l.id !== exclu && !!o && (l.cle !== o.cle || l.valeur !== o.valeur || l.secret !== o.secret)
    }).map((l) => [l.id, l]))
    origines = new Map(base.map((l) => [l.id, l]))
    const locales = lignes.filter((l) => l.id.startsWith('n:'))
    lignes = [...base.map((l) => { const s = sales.get(l.id); return s ? { ...l, cle: s.cle, valeur: s.valeur, secret: s.secret } : { ...l } }), ...locales]
    saisies = Object.fromEntries(Object.entries(saisies).filter(([id]) => id.startsWith('n:') || sales.has(id)))
  }

  async function chargerPortee(s: string) {
    detail = null
    lignes = []
    vus = {}
    saisies = {}
    try {
      const [p, b] = await Promise.all([quaiApi.portee(s), droits.administrer ? quaiApi.brouillon() : Promise.resolve(null)])
      if (s !== scope) return
      detail = p
      brouillon = b
      failed = false
      reconstruire()
    } catch (e) { failed = true; notify.error(e, 'Cette portée n’a pas pu être lue') }
  }

  $effect(() => { void chargerResume() })
  $effect(() => {
    const s = scope
    untrack(() => { mode = 'lignes'; texte = ''; apercu = null; decisions = {}; void chargerPortee(s) })
  })

  function envoyer(ops: Operation[], apres?: () => void, exclu = '') {
    file = file.then(async () => {
      try {
        brouillon = await quaiApi.ajouter(ops)
        apres?.()
        reconstruire(exclu)
        void chargerResume()
      } catch (e) { notify.error(e, 'Le brouillon n’a pas pu être complété') }
    })
    return file
  }

  function valider(l: Ligne) {
    if (!droits.administrer || l.herite) return
    const avant = l.id.startsWith('n:') ? null : (origines.get(l.id) ?? null)
    const cle = l.cle.trim()
    if (!cle) return
    if (!CLE_VALIDE.test(cle)) { notify.fail(`« ${cle} » : lettres, chiffres et _ seulement, sans chiffre au début.`); return }
    if (!avant && lignes.some((x) => x !== l && x.cle === cle && x.etat !== 'supprime')) { notify.fail(`« ${cle} » existe déjà dans cette portée.`); return }
    const ops = operationsDeLigne(scope, avant, { cle, valeur: l.valeur, secret: l.secret, valeurSaisie: !!saisies[l.id] || !avant })
    if (!ops.length) return
    const id = l.id
    void envoyer(ops, () => { if (id.startsWith('n:')) lignes = lignes.filter((x) => x.id !== id) }, id)
  }

  function quitter(e: FocusEvent, l: Ligne) {
    const ligne = e.currentTarget as HTMLElement
    if (e.relatedTarget instanceof Node && ligne.contains(e.relatedTarget)) return
    valider(l)
  }

  function retirer(l: Ligne) {
    if (l.id.startsWith('n:')) { lignes = lignes.filter((x) => x !== l); return }
    const op = operationRetrait(scope, l)
    if (op) void envoyer([op], undefined, l.id)
  }

  async function ajouterLigne() {
    const id = `n:${++compteur}`
    lignes = [...lignes, { id, cle: '', valeur: '', valeurConnue: true, secret: false, etat: 'nouveau', herite: false, injection: 'env' }]
    await tick()
    table?.querySelector<HTMLInputElement>(`[data-cle="${id}"]`)?.focus()
  }

  function entree(e: KeyboardEvent, i: number) {
    if (e.key !== 'Enter' || e.isComposing) return
    e.preventDefault()
    if (i === lignes.length - 1) void ajouterLigne()
    else (e.currentTarget as HTMLElement).blur()
  }

  async function oeil(l: Ligne) {
    if (vus[l.id] || saisies[l.id] || l.valeurConnue) { vus[l.id] = !vus[l.id]; return }
    if (!peutReveler(l, droits.administrer)) return
    const ok = await confirmer({ titre: `Afficher ${l.cle} ?`, message: `La valeur secrète de ${l.cle} (${nomPortee(scope)}) va s’afficher en clair. Chaque lecture est inscrite au journal d’audit.`, action: 'Afficher la valeur' })
    if (!ok) return
    try {
      const r = await quaiApi.reveler(scope, l.cle)
      l.valeur = r.value
      l.valeurConnue = true
      const o = origines.get(l.id)
      if (o) { o.valeur = r.value; o.valeurConnue = true }
      vus[l.id] = true
    } catch (e) { notify.error(e, 'La valeur n’a pas pu être lue') }
  }

  let tour = 0
  $effect(() => {
    const t = texte
    const d = detecter
    const s = scope
    const n = ++tour
    if (mode !== 'texte' || !t.trim() || !droits.administrer) { apercu = null; return }
    const minuterie = setTimeout(() => {
      quaiApi.apercu({ scope: s, text: t, detect_secrets: d }).then((a) => { if (n === tour) apercu = a }, (e) => { if (n === tour) { apercu = null; notify.error(e, 'L’aperçu est indisponible') } })
    }, 400)
    return () => clearTimeout(minuterie)
  })

  async function importer() {
    if (!apercu) return
    busy = true
    const choix = Object.fromEntries(apercu.entries.filter((e) => e.status === 'to_decide').map((e) => [e.key, decisions[e.key] ?? decisionParDefaut(e)]))
    try {
      const r = await quaiApi.importer({ scope, text: texte, detect_secrets: detecter, decisions: choix })
      brouillon = r
      notify.ok(r.added ? `${r.added} ${r.added > 1 ? 'opérations ajoutées' : 'opération ajoutée'} au brouillon.` : 'Rien à ajouter au brouillon.')
      texte = ''
      apercu = null
      decisions = {}
      mode = 'lignes'
      reconstruire()
      void chargerResume()
    } catch (e) { notify.error(e, 'Le collage n’a pas pu être ajouté au brouillon') } finally { busy = false }
  }

  let tourRecherche = 0
  $effect(() => {
    const v = q.trim()
    const n = ++tourRecherche
    if (!v) { recherche = null; return }
    const minuterie = setTimeout(() => {
      quaiApi.rechercher(v).then((r) => { if (n === tourRecherche) recherche = r }, (e) => { if (n === tourRecherche) notify.error(e, 'La recherche a échoué') })
    }, 300)
    return () => clearTimeout(minuterie)
  })

  async function toutAnnuler() {
    const ok = await confirmer({ titre: 'Abandonner le brouillon ?', message: `${resume.texte} seront perdus. Rien n’a encore été appliqué.`, action: 'Tout annuler', destructif: true })
    if (!ok) return
    try { await quaiApi.abandonner(); brouillon = await quaiApi.brouillon(); reconstruire(); void chargerResume() } catch (e) { notify.error(e, 'Le brouillon n’a pas pu être abandonné') }
  }

  async function appliquer() {
    busy = true
    const redeploy = redeployer && !!brouillon?.services.length
    try {
      const r = await quaiApi.appliquer(redeploy)
      revue = false
      notify.ok(`${r.applied} ${r.applied > 1 ? 'changements appliqués' : 'changement appliqué'}.`)
      const echecs = (r.redeploy ?? []).filter((x) => x.error)
      if (echecs.length) notify.fail(`Redéploiement en échec : ${echecs.map((x) => `${x.service} (${x.message ?? x.error})`).join(', ')}`)
      void chargerResume()
      await chargerPortee(scope)
    } catch (e) { notify.error(e, 'Le brouillon n’a pas pu être appliqué') } finally { busy = false }
  }
</script>

<div class="film-page qa-page qa-coffre">
  <a class="qa-retour" href={hrefs.quai()}>← Vue d’ensemble</a>
  <header class="qa-tete">
    <div class="qa-tete-texte">
      <h2 class="v-titre qa-grand">Variables et secrets</h2>
      <p class="qa-sous">On édite comme un .env, service par service. Rien n’est appliqué avant la revue des changements.</p>
    </div>
    <label class="qa-filtre">Rechercher partout <input class="plbls-input" type="search" placeholder="CLE, valeur non secrète, service" bind:value={q} /></label>
  </header>

  <div class="qa-coffre-corps">
    <nav class="qa-portees" aria-label="Portées">
      {#each coffre?.scopes ?? [] as s (s.scope)}
        <button class="qa-portee" aria-pressed={s.scope === scope && !recherche} onclick={() => { q = ''; router.go(hrefs.quai('coffre', s.scope)) }}>
          <span class="truncate">{nomPortee(s.scope)}</span>
          <span class="qa-portee-fin">
            {#if s.draft_changes}<span class="qa-point" role="img" aria-label="modifications en attente"></span>{/if}
            <span class="v-mono qa-petit">{s.variables}</span>
          </span>
        </button>
      {/each}
    </nav>

    <section class="qa-carte qa-editeur" aria-labelledby="qa-titre-portee">
      {#if recherche}
        <div class="qa-editeur-tete"><h3 id="qa-titre-portee" class="v-titre qa-moyen">Résultats pour « {q.trim()} »</h3></div>
        {#if !recherche.results.length && !recherche.services.length}
          <p class="v-note qa-marge">Aucun résultat.</p>
        {:else}
          <ul class="qa-resultats">
            {#each recherche.services as s (s)}
              <li><a href={hrefs.quai('coffre', s)} onclick={() => (q = '')}><strong>{s}</strong></a> <span class="v-note">service</span></li>
            {/each}
            {#each recherche.results as r (r.scope + r.key)}
              <li>
                <a href={hrefs.quai('coffre', r.scope)} onclick={() => (q = '')} class="v-mono">{r.key}</a>
                <span class="v-note">{nomPortee(r.scope)} · {r.secret ? 'secret' : (r.value ?? '')}{r.used_by.length ? ` · utilisée par ${r.used_by.join(', ')}` : ''}</span>
              </li>
            {/each}
          </ul>
          {#if recherche.truncated}<p class="v-note qa-marge">Résultats limités aux 200 premiers.</p>{/if}
        {/if}
      {:else if !detail}
        {#if failed}<p class="v-note qa-marge">Cette portée n’a pas pu être lue.</p>{:else}<Loader />{/if}
      {:else}
        <div class="qa-editeur-tete">
          <div>
            <h3 id="qa-titre-portee" class="v-titre qa-moyen">{nomPortee(detail.scope)}</h3>
            <p class="v-note">{detail.variables} {detail.variables > 1 ? 'variables' : 'variable'}, dont {detail.secrets} {detail.secrets > 1 ? 'secrets' : 'secret'}{detail.scope !== COMMUN ? ` · ${heritees} ${heritees > 1 ? 'héritées' : 'héritée'} des communs` : ''}</p>
          </div>
          {#if droits.administrer}
            <div class="v-seg" role="group" aria-label="Mode d’édition">
              <button aria-pressed={mode === 'lignes'} onclick={() => (mode = 'lignes')}>Lignes</button>
              <button aria-pressed={mode === 'texte'} onclick={() => (mode = 'texte')}>Coller un .env</button>
            </div>
          {/if}
        </div>

        {#if mode === 'lignes'}
          <div class="qa-table-defile" bind:this={table}>
            <table class="qa-table qa-lignes">
              <thead>
                <tr><th scope="col" class="qa-col-cle">Clé</th><th scope="col">Valeur</th><th scope="col" class="qa-col-secret">Secret</th><th scope="col" class="qa-col-x"><span class="plbls-sr-only">Actions</span></th></tr>
              </thead>
              <tbody>
                {#each lignes as l, i (l.id)}
                  {@const masque = l.secret && !vus[l.id]}
                  {@const lecture = !droits.administrer || l.herite || l.etat === 'supprime'}
                  <tr class:qa-modifie={l.etat !== ''} class:qa-supprime={l.etat === 'supprime'} onfocusout={(e) => quitter(e, l)}>
                    <td>
                      <input class="qa-champ-cle v-mono" aria-label="Clé" data-cle={l.id} bind:value={l.cle} readonly={lecture} spellcheck="false" autocomplete="off" />
                      {#if l.herite}<div class="qa-petit qa-sous-champ">hérité de Communs</div>{/if}
                      {#if scope === COMMUN && l.cle && !l.id.startsWith('n:')}
                        {@const h = [...heritiers(l)].sort()}
                        <div class="qa-petit qa-sous-champ qa-heritiers">
                          <span>{h.length ? `reçue par ${h.join(', ')}` : 'reçue par aucun service'}</span>
                          {#if droits.administrer && l.etat !== 'supprime' && l.etat !== 'renomme'}
                            <button class="qa-lien" onclick={() => ouvrirHeritiers(l)}>Choisir les services</button>
                          {/if}
                        </div>
                      {/if}
                    </td>
                    <td>
                      <div class="qa-valeur">
                        <input
                          class="qa-champ-valeur v-mono"
                          class:qa-champ-valeur--modifie={l.etat !== ''}
                          aria-label="Valeur de {l.cle || 'la nouvelle clé'}"
                          type={masque ? 'password' : 'text'}
                          placeholder={l.secret && !l.valeurConnue && !saisies[l.id] ? '•••••••• inchangé, tapez pour remplacer' : ''}
                          bind:value={l.valeur}
                          readonly={lecture}
                          spellcheck="false"
                          autocomplete="off"
                          oninput={() => (saisies[l.id] = true)}
                          onkeydown={(e) => entree(e, i)}
                        />
                        {#if l.secret && (l.valeurConnue || saisies[l.id] || peutReveler(l, droits.administrer))}
                          <button class="qa-oeil" aria-label="{vus[l.id] ? 'Masquer' : 'Afficher'} {l.cle}" aria-pressed={!!vus[l.id]} onclick={() => void oeil(l)}><Icon name="oeil" size={18} /></button>
                        {/if}
                      </div>
                      {#if l.etat}<div class="qa-badge">{l.etat === 'nouveau' ? 'Nouveau' : l.etat === 'modifie' ? 'Modifié' : l.etat === 'renomme' ? 'Renommé' : 'Supprimé'}</div>{/if}
                    </td>
                    <td>
                      <label class="plbls-checkbox qa-case">
                        <input class="plbls-checkbox__input" type="checkbox" bind:checked={l.secret} disabled={lecture} onchange={() => valider(l)} />
                        <span class="plbls-checkbox__case"></span>
                        <span class="plbls-sr-only">Secret</span>
                      </label>
                    </td>
                    <td>
                      {#if droits.administrer && l.etat !== 'supprime'}
                        <button class="qa-oeil qa-retirer" aria-label={l.herite ? `Ne plus hériter de ${l.cle}` : `Supprimer ${l.cle || 'la ligne'}`} onclick={() => retirer(l)}><Icon name="x" size={18} /></button>
                      {/if}
                    </td>
                  </tr>
                {:else}
                  <tr><td colspan="4" class="v-note">Aucune variable dans cette portée.</td></tr>
                {/each}
                {#if droits.administrer}
                  <tr>
                    <td colspan="4">
                      <div class="qa-ajouts">
                        <button class="qa-ajout" onclick={() => void ajouterLigne()}><Icon name="plus" size={16} /> Ajouter une ligne <span class="v-mono qa-petit">Entrée sur la dernière ligne</span></button>
                        {#if scope !== COMMUN}
                          <button class="qa-ajout" onclick={() => void ouvrirHeritage()}><Icon name="plus" size={16} /> Hériter d’une clé commune</button>
                        {/if}
                      </div>
                    </td>
                  </tr>
                {/if}
              </tbody>
            </table>
          </div>
        {:else}
          <div class="qa-collage">
            <div class="qa-collage-saisie">
              <label for="qa-colle" class="v-note">Collez un .env ou l’onglet Environment de Dokploy. Les secrets existants n’y apparaissent pas : une clé absente n’est pas supprimée.</label>
              <textarea id="qa-colle" class="qa-colle" rows="14" bind:value={texte} spellcheck="false" placeholder="CLE=valeur"></textarea>
              <label class="plbls-checkbox">
                <input class="plbls-checkbox__input" type="checkbox" bind:checked={detecter} />
                <span class="plbls-checkbox__case"></span>
                <span class="plbls-checkbox__texte">Détecter les secrets (clés en _KEY, _SECRET, _TOKEN, _PASSWORD, _PASS)</span>
              </label>
            </div>
            <div class="qa-collage-apercu">
              <h4 class="qa-apercu-titre">Ce qui va changer</h4>
              {#if !apercu}
                <p class="v-note">{texte.trim() ? 'Lecture du collage…' : 'L’aperçu s’affiche ici.'}</p>
              {:else}
                {#each apercu.errors as e (e.line)}<p class="v-note qa-rouge">Ligne {e.line} : {e.message}</p>{/each}
                {#each apercu.warnings as w (w.line)}<p class="v-note">Ligne {w.line} : {w.message}</p>{/each}
                {#each apercu.entries as e (e.key)}
                  {@const s = statutApercu(e)}
                  {@const choix = choixApercu(e)}
                  <div class="qa-apercu-ligne">
                    <span class="v-tag {s.tone}">{s.label}</span>
                    <div class="qa-apercu-corps">
                      <div class="v-mono">{e.key}</div>
                      <div class="qa-petit">{detailApercu(e)}</div>
                      {#if choix.length}
                        <select class="plbls-select qa-choix" aria-label="Décision pour {e.key}" value={decisions[e.key] ?? decisionParDefaut(e)} onchange={(ev) => (decisions[e.key] = (ev.currentTarget as HTMLSelectElement).value as Decision)}>
                          {#each choix as c (c.value)}<option value={c.value}>{c.label}</option>{/each}
                        </select>
                      {/if}
                    </div>
                  </div>
                {:else}
                  <p class="v-note">Aucune clé lue.</p>
                {/each}
                <button class="plbls-button" disabled={busy || !!apercu.errors.length || !nbImport} onclick={() => void importer()}>Ajouter au brouillon{nbImport ? ` (${nbImport})` : ''}</button>
              {/if}
            </div>
          </div>
        {/if}
      {/if}
    </section>
  </div>

  {#if droits.administrer && brouillon?.changes}
    <div class="qa-brouillon" role="region" aria-label="Brouillon">
      <div><strong>{resume.texte}</strong> · {resume.portees}</div>
      <div class="qa-brouillon-actions">
        {#if brouillon.services.length}
          <label class="plbls-checkbox">
            <input class="plbls-checkbox__input" type="checkbox" bind:checked={redeployer} />
            <span class="plbls-checkbox__case"></span>
            <span class="plbls-checkbox__texte">Redéployer {brouillon.services.length > 1 ? `les ${brouillon.services.length} services concernés` : 'le service concerné'}</span>
          </label>
        {/if}
        <button class="plbls-button plbls-button--contour" onclick={() => void toutAnnuler()}>Tout annuler</button>
        <button class="plbls-button v-rose" onclick={() => (revue = true)}>Revoir et appliquer</button>
      </div>
    </div>
  {/if}
</div>

{#if choixHeritage}
  <Modal title="Hériter de clés communes" onclose={() => (choixHeritage = null)}>
    <div class="qa-revue">
      {#if !choixHeritage.cles.length}
        <p class="v-note">{scope} hérite déjà de toutes les clés communes. Ajoutez une clé dans Communs pour la partager.</p>
      {:else}
        <p class="v-note">{scope} recevra ces variables à son prochain déploiement, après application du brouillon. Sa propre valeur l’emporte sur la commune.</p>
        <div class="qa-liste-choix">
          {#each choixHeritage.cles as c (c.cle)}
            <label class="plbls-checkbox">
              <input class="plbls-checkbox__input" type="checkbox" bind:checked={choixHeritage.coches[c.cle]} />
              <span class="plbls-checkbox__case"></span>
              <span class="plbls-checkbox__texte"><span class="v-mono">{c.cle}</span> <span class="qa-petit">{c.secret ? 'secret' : c.valeur}{c.surchargee ? ' · surchargée par la valeur propre du service' : ''}</span></span>
            </label>
          {/each}
        </div>
      {/if}
      <div class="qa-revue-actions">
        <button class="plbls-button plbls-button--contour" onclick={() => (choixHeritage = null)}>Annuler</button>
        <button class="plbls-button" disabled={!nbHeritage} onclick={heriter}>Hériter{nbHeritage ? ` (${nbHeritage})` : ''}</button>
      </div>
    </div>
  </Modal>
{/if}

{#if choixHeritiers}
  <Modal title="Services qui reçoivent {choixHeritiers.cle}" onclose={() => (choixHeritiers = null)}>
    <div class="qa-revue">
      {#if !services.length}
        <p class="v-note">Aucun service : créez-en un pour lui partager cette clé.</p>
      {:else}
        <p class="v-note">Les services cochés héritent de {choixHeritiers.cle} ; un service qui a sa propre valeur garde la sienne.</p>
        <div class="qa-liste-choix">
          {#each services as s (s)}
            <label class="plbls-checkbox">
              <input class="plbls-checkbox__input" type="checkbox" bind:checked={choixHeritiers.coches[s]} />
              <span class="plbls-checkbox__case"></span>
              <span class="plbls-checkbox__texte">{s}</span>
            </label>
          {/each}
        </div>
      {/if}
      <div class="qa-revue-actions">
        <button class="plbls-button plbls-button--contour" onclick={() => (choixHeritiers = null)}>Annuler</button>
        <button class="plbls-button" disabled={!opsHeritiers.length} onclick={enregistrerHeritiers}>Ajouter au brouillon{opsHeritiers.length ? ` (${opsHeritiers.length})` : ''}</button>
      </div>
    </div>
  </Modal>
{/if}

{#if revue && brouillon}
  <Modal title="Revoir et appliquer" wide onclose={() => (revue = false)}>
    <div class="qa-revue">
      {#each brouillon.scopes.filter((p) => p.changes.length) as p (p.scope)}
        <section>
          <h4 class="qa-apercu-titre">{nomPortee(p.scope)}</h4>
          {#each p.changes as c (c.change + c.key)}
            {@const info = changementInfo(c)}
            <div class="qa-apercu-ligne">
              <span class="v-tag {info.tone}">{info.label}</span>
              <div class="qa-apercu-corps"><div class="v-mono">{c.key}</div><div class="qa-petit">{detailChangement(c)}</div></div>
            </div>
          {/each}
        </section>
      {/each}
      {#each brouillon.errors as e (e.operation)}<p class="v-note qa-rouge">Opération ignorée : {e.message}</p>{/each}
      <p class="v-note">
        {#if !brouillon.services.length}Aucun service n’utilise ces variables : rien à redéployer.
        {:else if redeployer}Après l’écriture, {brouillon.services.join(', ')} {brouillon.services.length > 1 ? 'seront redéployés' : 'sera redéployé'} (bleu-vert sans coupure, sinon recréation).
        {:else}Les conteneurs de {brouillon.services.join(', ')} garderont leurs anciennes valeurs jusqu’à leur prochain déploiement.{/if}
      </p>
      <div class="qa-revue-actions">
        <button class="plbls-button plbls-button--contour" onclick={() => (revue = false)}>Annuler</button>
        <button class="plbls-button" disabled={busy} onclick={() => void appliquer()}>Appliquer {resume.texte}</button>
      </div>
    </div>
  </Modal>
{/if}

<style>
  .qa-coffre { padding-bottom: 0; }
  .qa-retour { font-size: 14px; color: var(--rose-texte); text-decoration: none; }
  .qa-tete { display: flex; flex-wrap: wrap; gap: var(--espace-4); align-items: flex-end; justify-content: space-between; }
  .qa-tete-texte { display: flex; flex-direction: column; gap: 6px; max-width: 680px; }
  .qa-grand { font-size: clamp(28px, 5vw, 40px); }
  .qa-sous { margin: 0; color: var(--encre-2); font-size: 15px; line-height: 1.5; }
  .qa-filtre { display: flex; flex-wrap: wrap; gap: var(--espace-2); align-items: center; font-size: 14px; color: var(--encre-2); }
  .qa-filtre input { width: min(280px, 100%); border-radius: var(--r-p); }
  .qa-coffre-corps { display: flex; flex-wrap: wrap; gap: var(--espace-6); align-items: flex-start; }
  .qa-portees { flex: 1 1 200px; max-width: 260px; display: flex; flex-direction: column; gap: 2px; }
  .qa-portee { min-height: 44px; padding: 0 12px; border: 0; border-radius: var(--r-s); background: transparent; color: var(--encre); font: inherit; font-size: 14px; display: flex; justify-content: space-between; align-items: center; gap: var(--espace-2); text-align: left; cursor: pointer; }
  .qa-portee:hover { background: var(--papier-2); }
  .qa-portee[aria-pressed='true'] { background: var(--encre); color: var(--papier); }
  .qa-portee[aria-pressed='true'] .qa-petit { color: inherit; opacity: 0.75; }
  .qa-portee:focus-visible { outline: none; box-shadow: var(--anneau); }
  .qa-portee-fin { display: flex; gap: 6px; align-items: center; }
  .qa-point { width: 8px; height: 8px; border-radius: 50%; background: var(--rose-fonce); }
  .qa-editeur { flex: 999 1 560px; min-width: 0; padding: 0; overflow: hidden; }
  .qa-editeur-tete { display: flex; flex-wrap: wrap; gap: var(--espace-3); align-items: center; justify-content: space-between; padding: 18px 22px; border-bottom: 1px solid var(--trait); }
  .qa-editeur-tete p { margin: 2px 0 0; }
  .qa-marge { padding: 18px 22px; }
  .qa-table-defile { overflow-x: auto; }
  .qa-lignes { min-width: 640px; }
  .qa-col-cle { width: 30%; }
  .qa-col-secret { width: 72px; }
  .qa-col-x { width: 40px; }
  .qa-lignes td { padding-top: 6px; padding-bottom: 6px; vertical-align: top; }
  .qa-modifie { background: color-mix(in srgb, var(--rose-doux) 55%, transparent); }
  .qa-supprime .qa-champ-cle, .qa-supprime .qa-champ-valeur { text-decoration: line-through; opacity: 0.6; }
  .qa-champ-cle, .qa-champ-valeur { width: 100%; box-sizing: border-box; min-height: 40px; padding: 0 10px; border-radius: var(--r-s); color: var(--encre); font-size: 13px; }
  .qa-champ-cle { border: 1px solid transparent; background: transparent; }
  .qa-champ-cle:not([readonly]):hover { border-color: var(--trait); }
  .qa-champ-valeur { flex: 1; min-width: 0; border: 1px solid var(--trait); background: var(--surface-2); }
  .qa-champ-valeur--modifie { border-color: var(--rose-fonce); background: var(--surface); }
  .qa-champ-cle:focus-visible, .qa-champ-valeur:focus-visible { outline: none; border-color: var(--encre); box-shadow: var(--halo); }
  .qa-champ-valeur::placeholder { color: var(--gris-2); }
  .qa-sous-champ { padding: 2px 10px 0; }
  .qa-valeur { display: flex; gap: 6px; align-items: center; }
  .qa-oeil { flex: none; width: 40px; height: 40px; display: grid; place-items: center; border: 1px solid var(--trait); border-radius: var(--r-s); background: var(--surface); color: var(--encre-2); cursor: pointer; }
  .qa-oeil[aria-pressed='true'] { background: var(--papier-2); }
  .qa-oeil:focus-visible { outline: none; box-shadow: var(--anneau); }
  .qa-retirer { border-color: transparent; background: transparent; color: var(--gris); }
  .qa-retirer:hover { color: var(--danger); }
  .qa-badge { padding: 4px 4px 0; font-size: 12px; font-weight: 600; color: var(--rose-texte); }
  .qa-case { min-height: 40px; }
  .qa-ajout { display: inline-flex; gap: var(--espace-2); align-items: center; min-height: 40px; padding: 0 14px; border: 1px dashed var(--trait-fort); border-radius: var(--r-s); background: transparent; color: var(--encre-2); font: inherit; font-size: 14px; cursor: pointer; }
  .qa-ajout:hover { background: var(--papier-2); }
  .qa-ajouts { display: flex; flex-wrap: wrap; gap: var(--espace-2); }
  .qa-heritiers { display: flex; flex-wrap: wrap; gap: 4px 10px; align-items: baseline; }
  .qa-lien { padding: 0; border: 0; background: none; color: var(--rose-texte); font: inherit; text-decoration: underline; cursor: pointer; }
  .qa-lien:focus-visible { outline: none; box-shadow: var(--anneau); }
  .qa-liste-choix { display: flex; flex-direction: column; gap: var(--espace-2); max-height: 50vh; overflow-y: auto; }
  .qa-collage { display: flex; flex-wrap: wrap; }
  .qa-collage-saisie { flex: 1 1 340px; min-width: 0; padding: 18px 22px; display: flex; flex-direction: column; gap: 10px; border-right: 1px solid var(--trait); }
  .qa-colle { width: 100%; box-sizing: border-box; padding: 14px; border: 1px solid var(--trait-fort); border-radius: var(--r); background: var(--dock-fond); color: var(--dock-texte); font-family: var(--f-mono); font-size: 13px; line-height: 1.7; resize: vertical; }
  .qa-colle:focus-visible { outline: none; box-shadow: var(--halo); }
  .qa-collage-apercu { flex: 1 1 300px; min-width: 0; padding: 18px 22px; display: flex; flex-direction: column; gap: var(--espace-2); }
  .qa-apercu-titre { margin: 0 0 4px; font-size: 15px; font-family: var(--f-texte); letter-spacing: 0; }
  .qa-apercu-ligne { display: flex; gap: 10px; align-items: baseline; padding: 8px 0; border-top: 1px solid var(--trait); }
  .qa-apercu-ligne .v-tag { flex: none; }
  .qa-apercu-corps { min-width: 0; display: flex; flex-direction: column; gap: 2px; overflow-wrap: anywhere; }
  .qa-choix { margin-top: 4px; min-height: 36px; }
  .qa-resultats { list-style: none; margin: 0; padding: 8px 22px 18px; display: flex; flex-direction: column; }
  .qa-resultats li { display: flex; flex-wrap: wrap; gap: var(--espace-2); align-items: baseline; padding: 10px 0; border-top: 1px solid var(--trait); }
  .qa-resultats a { color: var(--encre); }
  .qa-brouillon { position: sticky; bottom: 0; padding: 14px clamp(16px, 4vw, 40px); border-radius: var(--r-l); box-shadow: var(--o2); background: var(--dock-fond); color: var(--dock-texte); display: flex; flex-wrap: wrap; gap: var(--espace-3); align-items: center; justify-content: space-between; font-size: 14px; z-index: 2; }
  .qa-brouillon :global(.plbls-checkbox__texte) { color: inherit; }
  .qa-brouillon .plbls-button--contour { background: transparent; color: inherit; border-color: color-mix(in srgb, var(--dock-texte) 35%, transparent); }
  .qa-brouillon-actions { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; }
  .qa-revue { display: flex; flex-direction: column; gap: var(--espace-4); }
  .qa-revue-actions { display: flex; flex-wrap: wrap; gap: var(--espace-2); justify-content: flex-end; }
</style>
