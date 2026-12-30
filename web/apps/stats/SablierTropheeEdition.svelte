<script lang="ts">
  import { Attente, BarreActions, confirmer, EtatVide, Icon, NOMS_ICONES, traceIcone, type IconName, Interrupteur, Alerte, Segments, Bouton } from '@plbls/ui-svelte'
  import { onMount, tick } from 'svelte'
  import { ApiError } from '../../socle/http'
  import { completerEntete } from '../../socle/lib/entete.svelte'
  import { router } from '../../socle/lib/route.svelte'
  import { hrefStats } from './adresses'
  import { notify } from '../../socle/lib/ui'
  import { choisirExploit, choisirStat, cleDepuisNom, decimale, estSerie, exploitDe, formulaireDe, formulaireVide, ICONES_SUGGEREES, MAX_PALIERS, NOM_DOMAINE_COURT, NOM_GRAIN, statDe, UNITE_SAISIE, uniteDe, versRequete, type Erreurs, type Formulaire } from './admin'
  import { messageDe } from './admin.svelte'
  import { adminApi, type Catalogue, type GenreTrophee, type GrainTrophee, type TropheeAdmin } from './sablier'

  let { id }: { id: number | null } = $props()
  let catalogue = $state.raw<Catalogue | null>(null)
  let original = $state.raw<TropheeAdmin | null>(null)
  let f = $state<Formulaire | null>(null)
  let erreurs = $state.raw<Erreurs>({})
  let chargement = $state('')
  let absent = $state(false)
  let refus = $state('')
  let envoi = $state(false)
  let toutes = $state(false)
  let initial = ''
  let formulaire = $state<HTMLFormElement>()
  const cle = () => `sablier.trophee.${id ?? 'nouveau'}`
  const curseur = (champ: HTMLInputElement) => champ.focus()

  function ouvrir(vierge: Formulaire) {
    initial = JSON.stringify(vierge)
    const brouillon = sessionStorage.getItem(cle())
    f = brouillon ? { ...vierge, ...(JSON.parse(brouillon) as Formulaire) } : vierge
  }
  const oublier = () => { initial = JSON.stringify(f); sessionStorage.removeItem(cle()) }
  $effect(() => {
    if (!f) return
    const texte = JSON.stringify(f)
    if (texte === initial) sessionStorage.removeItem(cle())
    else sessionStorage.setItem(cle(), texte)
  })

  async function annuler() {
    if (JSON.stringify(f) !== initial && !(await confirmer({ titre: 'Abandonner ce trophée ?', message: 'Ce que tu as écrit sera perdu.', action: 'Abandonner', annuler: 'Continuer', destructif: true }))) return
    oublier()
    router.remonter(retour)
  }

  async function charger() {
    try {
      const [c, liste] = await Promise.all([adminApi.catalogue(), id === null ? Promise.resolve([]) : adminApi.trophees()])
      catalogue = c
      if (id === null) { ouvrir(formulaireVide(c)); return }
      const t = liste.find((x) => x.id === id)
      if (!t) { absent = true; return }
      original = t
      ouvrir(formulaireDe(t, c))
    } catch (e) {
      chargement = messageDe(e)
    }
  }
  onMount(() => { void charger() })

  const retour = hrefStats('admin', 'trophees')
  const unite = $derived(f ? uniteDe(catalogue, f) : 'count')
  const exploit = $derived(f ? exploitDe(catalogue, f.exploit) : undefined)
  const icones = $derived<IconName[]>(toutes ? NOMS_ICONES : [...new Set([...(f && traceIcone(f.icone as IconName) ? [f.icone as IconName] : []), ...ICONES_SUGGEREES])])

  function nommer(nom: string) {
    if (!f) return
    f.nom = nom
    if (id === null) f.cle = cleDepuisNom(nom)
  }

  async function montrerErreur() {
    await tick()
    formulaire?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus()
  }

  async function enregistrerTrophee(e: SubmitEvent) {
    e.preventDefault()
    if (!f || envoi) return
    refus = ''
    const r = versRequete($state.snapshot(f), catalogue, NOMS_ICONES, original)
    if (!r.ok) { erreurs = r.erreurs; await montrerErreur(); return }
    erreurs = {}
    if (original && !Object.keys(r.corps).length) { oublier(); router.remonter(retour); return }
    envoi = true
    try {
      const t = original ? await adminApi.modifier(original.id, r.corps) : await adminApi.creer(r.corps)
      notify.ok(original ? `« ${t.name} » est modifié.` : `« ${t.name} » est créé.`)
      oublier()
      router.remonter(retour)
    } catch (err) {
      if (err instanceof ApiError && err.status === 409) { erreurs = { nom: 'Un trophée utilise déjà ce nom. Choisis-en un autre.' }; await montrerErreur() }
      else refus = messageDe(err)
    } finally {
      envoi = false
    }
  }

  completerEntete(() => ({ titre: id === null ? 'Nouveau trophée' : original ? `Modifier « ${original.name} »` : 'Modifier un trophée', retour: { label: 'Trophées', href: retour } }))
</script>

<section class="sab-sec" aria-label={id === null ? 'Créer un trophée' : 'Modifier un trophée'}>
  {#if absent}
    <EtatVide titre="Ce trophée n’existe plus" texte="Il a peut-être été supprimé." />
  {:else if !f}
    <Attente titre="Les stats ne s’affichent pas" erreur={chargement} reessayer={() => charger()} texte="Lecture du trophée…" />
  {:else}
    <form class="sab-sec" novalidate onsubmit={enregistrerTrophee} bind:this={formulaire}>
      <div class="sab-g sab-g2">
        <div class="sab-card">
          <div class="plbls-field">
            <label class="plbls-field__label" for="sab-t-nom">Nom</label>
            <input id="sab-t-nom" class="plbls-input" class:plbls-input--error={erreurs.nom} type="text" maxlength="60" use:curseur value={f.nom} oninput={(e) => nommer(e.currentTarget.value)} aria-invalid={!!erreurs.nom} aria-describedby={erreurs.nom ? 'sab-e-nom' : undefined} />
            {#if erreurs.nom}<p class="plbls-field__message" id="sab-e-nom">{erreurs.nom}</p>{/if}
          </div>
          <div class="plbls-field">
            <label class="plbls-field__label" for="sab-t-desc">Description</label>
            <input id="sab-t-desc" class="plbls-input" class:plbls-input--error={erreurs.description} type="text" maxlength="200" bind:value={f.description} aria-invalid={!!erreurs.description} aria-describedby={erreurs.description ? 'sab-e-desc' : undefined} />
            {#if erreurs.description}<p class="plbls-field__message" id="sab-e-desc">{erreurs.description}</p>{/if}
          </div>
          <div class="plbls-field">
            <span class="plbls-field__label" id="sab-t-icone">Icône</span>
            <div class="sab-ligne" role="group" aria-labelledby="sab-t-icone">
              {#each icones as nom (nom)}
                <button class="v-ib sab-icone" type="button" aria-label="Icône {nom}" title={nom} aria-pressed={f.icone === nom} onclick={() => { if (f) f.icone = nom }}><Icon name={nom} size={22} /></button>
              {/each}
              <Bouton variante="contour" compact aria-pressed={toutes} onclick={() => (toutes = !toutes)}>{toutes ? 'Moins d’icônes' : 'Toutes les icônes'}</Bouton>
            </div>
            {#if erreurs.icone}<p class="plbls-field__message">{erreurs.icone}</p>{/if}
          </div>
          <Interrupteur class="sab-reg sab-reg--trait" texteAvant classeTexte="sab-col sab-grow sab-serre" role="switch" aria-label="Trophée caché" bind:checked={f.cache}><b>Trophée caché</b><span class="sab-note">Invisible tant qu’il n’est pas débloqué.</span></Interrupteur>
          <Interrupteur class="sab-reg sab-reg--trait" texteAvant classeTexte="sab-col sab-grow sab-serre" role="switch" aria-label="Actif" bind:checked={f.actif}><b>Actif</b><span class="sab-note">Désactivé, il n’est plus affiché à personne ; il revient s’il est réactivé.</span></Interrupteur>
        </div>
        <div class="sab-card">
          {#if !original}
            <div class="plbls-field">
              <span class="plbls-field__label">Genre</span>
              <Segments class="sab-onglets" label="Genre" bind:valeur={f.genre} options={[{ valeur: 'tiers' as GenreTrophee, label: 'Paliers' }, { valeur: 'exploit' as GenreTrophee, label: 'Exploit particulier' }]} />
            </div>
          {/if}
          {#if f.genre === 'tiers'}
            <div class="plbls-field">
              <label class="plbls-field__label" for="sab-t-stat">Ce qui est compté</label>
              <select id="sab-t-stat" class="plbls-select" aria-invalid={!!erreurs.stat} value={f.stat} onchange={(e) => { if (f) f = choisirStat($state.snapshot(f), catalogue, e.currentTarget.value) }}>
                {#each (catalogue?.stats ?? []).filter((s) => s.tiers) as s (s.key)}<option value={s.key}>{NOM_DOMAINE_COURT[s.domain]} · {s.label.toLowerCase()}</option>{/each}
              </select>
              {#if erreurs.stat}<p class="plbls-field__message">{erreurs.stat}</p>{/if}
            </div>
            {#if !estSerie(f.stat)}
              <div class="plbls-field">
                <label class="plbls-field__label" for="sab-t-periode">Période</label>
                <select id="sab-t-periode" class="plbls-select" aria-invalid={!!erreurs.periode} value={f.periode} onchange={(e) => { if (f) f.periode = e.currentTarget.value as GrainTrophee }}>
                  {#each catalogue?.periods ?? [] as p (p)}<option value={p}>{NOM_GRAIN[p]}</option>{/each}
                </select>
                {#if erreurs.periode}<p class="plbls-field__message">{erreurs.periode}</p>{/if}
              </div>
            {/if}
            <fieldset class="sab-fieldset">
              <legend class="plbls-field__label">Seuils par palier{UNITE_SAISIE[statDe(catalogue, f.stat)?.unit ?? 'count'] ? `, ${UNITE_SAISIE[statDe(catalogue, f.stat)?.unit ?? 'count']}` : ''}</legend>
              <div class="sab-g sab-g3 sab-g--serre">
                {#each f.seuils as _, i (i)}
                  <div class="plbls-field">
                    <label class="plbls-field__label" for="sab-t-seuil-{i}">Palier {i + 1}</label>
                    <input id="sab-t-seuil-{i}" class="plbls-input" class:plbls-input--error={erreurs.seuils} type="text" inputmode={decimale(unite) ? 'decimal' : 'numeric'} bind:value={f.seuils[i]} aria-invalid={!!erreurs.seuils} />
                  </div>
                {/each}
              </div>
              {#if erreurs.seuils}<p class="plbls-field__message" role="alert">{erreurs.seuils}</p>{/if}
              <div class="sab-ligne">
                {#if f.seuils.length < MAX_PALIERS}<Bouton variante="contour" compact onclick={() => f?.seuils.push('')}><Icon name="plus" size={16} />Ajouter un palier</Bouton>{/if}
                {#if f.seuils.length > 1}<Bouton variante="contour" compact onclick={() => f?.seuils.pop()}><Icon name="minus" size={16} />Retirer le dernier</Bouton>{/if}
              </div>
            </fieldset>
            {#if original}<div class="sab-alerte" role="note"><Icon name="trophee" size={18} /><p>Un seuil abaissé débloque à l’enregistrement les personnes dont l’historique l’atteint ; un seuil relevé ne retire rien. Un trophée déjà débloqué le reste.</p></div>{/if}
          {:else}
            <div class="plbls-field">
              <label class="plbls-field__label" for="sab-t-exploit">Exploit particulier</label>
              <select id="sab-t-exploit" class="plbls-select" aria-invalid={!!erreurs.exploit} value={f.exploit} onchange={(e) => { if (f) f = choisirExploit($state.snapshot(f), catalogue, e.currentTarget.value) }}>
                {#each catalogue?.exploits ?? [] as x (x.key)}<option value={x.key}>{NOM_DOMAINE_COURT[x.domain]} · {x.label.toLowerCase()}</option>{/each}
              </select>
              {#if exploit}<p class="plbls-field__aide">Condition : {exploit.condition}.</p>{/if}
              {#if erreurs.exploit}<p class="plbls-field__message">{erreurs.exploit}</p>{/if}
            </div>
            {#if exploit && exploit.default_parameter !== null}
              <div class="plbls-field">
                <label class="plbls-field__label" for="sab-t-param">Valeur à atteindre{UNITE_SAISIE[exploit.unit] ? `, ${UNITE_SAISIE[exploit.unit]}` : ''}</label>
                <input id="sab-t-param" class="plbls-input" class:plbls-input--error={erreurs.parametre} type="text" inputmode={decimale(exploit.unit) ? 'decimal' : 'numeric'} bind:value={f.parametre} aria-invalid={!!erreurs.parametre} />
                {#if erreurs.parametre}<p class="plbls-field__message" role="alert">{erreurs.parametre}</p>{/if}
              </div>
            {/if}
          {/if}
        </div>
      </div>
      {#if refus}<Alerte ton="danger">Le serveur a refusé : {refus}</Alerte>{/if}
      <BarreActions active={false}>
        <Bouton variante="contour" onclick={() => void annuler()}>Annuler</Bouton>
        <Bouton type="submit" disabled={envoi}>{envoi ? 'Enregistrement…' : 'Enregistrer'}</Bouton>
      </BarreActions>
    </form>
  {/if}
</section>
