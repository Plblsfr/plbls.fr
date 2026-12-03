<script lang="ts">
  import Icon from './Icon.svelte'
  import Loader from './Loader.svelte'
  import { confirmer, estErreurApi, hrefs, messageOf, notify, router } from './hote'
  import { CHAMPS_AVANCES, champErreurServeur, composeComplet, DEFAUTS, definitionDuFormulaire, formulaireDepuisCompose, formulaireService, referencesCoffre, GENRES_SONDE, REDEMARRAGES, validerService, variablesSecretes, type ChampFormulaire, type ErreurChamp, type FormService } from './definition'
  import { dateHeure, fichierDumpAccepte, imagePostgres, quaiApi, taille, type DumpInit, statutServiceImport, transmettreCompose, type ApercuImport, type DroitsQuai, type RemarqueImport, type Service, type ServiceImport } from './quai'

  let { nom, droits }: { nom?: string; droits: DroitsQuai } = $props()

  const creation = $derived(!nom)
  let f = $state<FormService>(formulaireService())
  let service = $state.raw<Service | null>(null)
  let failed = $state(false)
  let busy = $state(false)
  let erreurs = $state.raw<ErreurChamp[]>([])
  let avance = $state(false)
  let demarrer = $state(false)
  let services = $state.raw<string[]>([])
  let reseauxConnus = $state.raw<string[]>([])
  let volumesConnus = $state.raw<string[]>([])
  let compose = $state('')
  let envCompose = $state('')
  let projetCompose = $state('')
  let lectureCompose = $state.raw<ApercuImport | null>(null)
  let lecture = $state(false)
  let dump = $state.raw<DumpInit | null>(null)
  let dumpChoisi = $state.raw<File | null>(null)
  let envoiDump = $state(false)
  let repris = $state.raw<{ service: string; remarques: RemarqueImport[] } | null>(null)

  const apercu = $derived(JSON.stringify(definitionDuFormulaire(f), null, 2))
  const secretes = $derived(variablesSecretes(f))
  const references = $derived(repris ? referencesCoffre(f) : [])

  async function lireFichierCompose(e: Event) {
    const fichier = (e.currentTarget as HTMLInputElement).files?.[0]
    if (!fichier) return
    try { compose = await fichier.text() } catch (err) { notify.error(err, 'Le fichier n’a pas pu être lu') }
  }

  async function lireCompose() {
    if (!compose.trim()) return
    lecture = true
    try {
      const a = await quaiApi.apercuCompose({ compose: composeComplet(compose), project: projetCompose.trim() || undefined, ...(envCompose.trim() ? { env: envCompose } : {}), from_containers: false, prefix: '' })
      lectureCompose = a
      const utilisables = a.services.filter((x) => x.definition && x.status !== 'error')
      if (a.services.length === 1 && utilisables.length === 1) reprendre(utilisables[0])
    } catch (e) { notify.error(e, 'Le compose n’a pas pu être lu') } finally { lecture = false }
  }

  function reprendre(x: ServiceImport) {
    if (!x.definition || !lectureCompose) return
    f = formulaireDepuisCompose(x, nom)
    erreurs = []
    if (Object.values(champsAvancesRemplis(f)).some(Boolean)) avance = true
    repris = { service: x.compose_service, remarques: [...lectureCompose.warnings, ...lectureCompose.notes].filter((r) => r.service === x.name || r.service === x.compose_service) }
    notify.ok(`Formulaire pré-rempli depuis ${x.compose_service} : rien n’est enregistré avant « ${nom ? 'Enregistrer la définition' : 'Créer le service'} ».`)
  }

  function choisirDump(e: Event) {
    const fichier = (e.currentTarget as HTMLInputElement).files?.[0] ?? null
    ;(e.currentTarget as HTMLInputElement).value = ''
    if (!fichier) return
    if (!fichierDumpAccepte(fichier.name)) { notify.fail(`« ${fichier.name} » : un dump .sql ou .sql.gz est attendu.`); return }
    if (nom) void envoyerDump(nom, fichier)
    else dumpChoisi = fichier
  }

  async function envoyerDump(service: string, fichier: File) {
    envoiDump = true
    try {
      dump = await quaiApi.envoyerDump(service, fichier)
      notify.ok(`Dump ${fichier.name} enregistré pour ${service}.`)
      return true
    } catch (e) { notify.error(e, 'Le dump n’a pas pu être envoyé'); return false } finally { envoiDump = false }
  }

  async function supprimerDump() {
    if (!nom || !dump) return
    const ok = await confirmer({ titre: 'Supprimer le dump ?', message: `${dump.filename} ne sera plus monté dans les prochains conteneurs de ${nom}. La base déjà créée n’est pas touchée.`, action: 'Supprimer', destructif: true })
    if (!ok) return
    try { await quaiApi.supprimerDump(nom); dump = null; notify.ok('Dump supprimé.') } catch (e) { notify.error(e, 'Le dump n’a pas pu être supprimé') }
  }

  function toutImporter() {
    transmettreCompose({ compose: composeComplet(compose), env: envCompose, projet: projetCompose.trim() })
    router.go(hrefs.quai('import'))
  }
  const lienCoffre = $derived(nom ? hrefs.quai('coffre', nom) : hrefs.quai('coffre'))
  const de = (c: ChampFormulaire) => erreurs.filter((e) => e.champ === c)
  const enErreur = (c: ChampFormulaire) => erreurs.some((e) => e.champ === c)

  async function load() {
    if (nom) {
      try {
        service = await quaiApi.service(nom)
        f = formulaireService(service)
        quaiApi.dumpInit(nom).then((d) => (dump = d), () => (dump = null))
        if (Object.values(champsAvancesRemplis(f)).some(Boolean)) avance = true
        failed = false
      } catch (e) { failed = true; notify.error(e, 'Le service n’a pas pu être lu') }
    }
    quaiApi.services().then((r) => (services = r.services.map((s) => s.name).filter((n) => n !== nom)), () => {})
    quaiApi.reseaux().then((r) => (reseauxConnus = r.networks.map((n) => n.name)), () => {})
    quaiApi.volumes().then((r) => (volumesConnus = r.volumes.map((v) => v.name)), () => {})
  }
  $effect(() => { if (droits.administrer) void load() })

  function champsAvancesRemplis(x: FormService): Partial<Record<ChampFormulaire, boolean>> {
    return {
      commande: x.commande.length > 0,
      redemarrage: x.redemarrage !== DEFAUTS.redemarrage,
      delais: (x.delai_arret_s ?? DEFAUTS.delai_arret_s) !== DEFAUTS.delai_arret_s || (x.delai_drainage_s ?? DEFAUTS.delai_drainage_s) !== DEFAUTS.delai_drainage_s,
      durcissement: !!(x.cap_drop.length || x.cap_add.length || x.sans_nouveaux_privileges || x.racine_lecture_seule || x.tmpfs.length || x.utilisateur),
      fichiers: x.fichiers.length > 0,
      dependances: x.dependances.length > 0,
      ports: x.ports.some((p) => p.host_end !== null || p.container_end !== null),
    }
  }

  function montrer(liste: ErreurChamp[]) {
    erreurs = liste
    if (liste.some((e) => CHAMPS_AVANCES.includes(e.champ))) avance = true
    requestAnimationFrame(() => document.querySelector('.qa-sf [aria-invalid="true"], .qa-sf .qa-faute')?.scrollIntoView({ block: 'center', behavior: 'smooth' }))
  }

  async function enregistrer() {
    const locales = validerService(f, creation)
    if (locales.length) return montrer(locales)
    erreurs = []
    const d = definitionDuFormulaire(f)
    busy = true
    try {
      if (nom) {
        const s = await quaiApi.modifierService(nom, d)
        const perimes = s.containers?.filter((c) => !c.up_to_date).length ?? 0
        notify.ok(perimes ? `Définition enregistrée : ${perimes} ${perimes > 1 ? 'conteneurs ne sont plus à jour' : 'conteneur n’est plus à jour'}, à redéployer.` : 'Définition enregistrée.')
        router.go(hrefs.quai('service', nom))
      } else {
        const s = await quaiApi.creerService(d)
        notify.ok(`Service ${s.name} créé.`)
        const dumpPret = !dumpChoisi || (await envoyerDump(s.name, dumpChoisi))
        if (!dumpPret) { router.go(hrefs.quai('service-modifier', s.name)); return }
        if (demarrer && droits.piloter) {
          try { await quaiApi.demarrer(s.name); notify.ok('Service démarré.') } catch (e) { notify.error(e, 'Le service est créé, mais il n’a pas pu démarrer') }
        }
        router.go(hrefs.quai('service', s.name))
      }
    } catch (e) {
      if (estErreurApi(e) && (e.status === 400 || e.status === 409)) montrer([{ champ: champErreurServeur(e.code, e.message), message: messageOf(e) }])
      else notify.error(e, nom ? 'La définition n’a pas pu être enregistrée' : 'Le service n’a pas pu être créé')
    } finally { busy = false }
  }
</script>

{#snippet fautes(c: ChampFormulaire)}
  {#each de(c) as e, i (i)}<p class="qa-faute" role="alert">{e.message}</p>{/each}
{/snippet}

{#snippet retirer(label: string, action: () => void)}
  <button type="button" class="qa-retirer" aria-label={label} onclick={action}><Icon name="x" size={18} /></button>
{/snippet}

{#snippet ajouter(label: string, action: () => void)}
  <button type="button" class="plbls-button plbls-button--compact plbls-button--discret qa-gauche" onclick={action}><Icon name="plus" size={14} /> {label}</button>
{/snippet}

{#snippet textes(liste: string[], nomLigne: string, placeholder: string, liste_id?: string)}
  {#each liste as _, i (i)}
    <div class="qa-ligne">
      <input class="plbls-input v-mono grow" aria-label="{nomLigne} {i + 1}" bind:value={liste[i]} {placeholder} list={liste_id} autocomplete="off" spellcheck="false" />
      {@render retirer(`Retirer ${nomLigne.toLocaleLowerCase('fr')} ${liste[i] || i + 1}`, () => liste.splice(i, 1))}
    </div>
  {/each}
{/snippet}

<div class="film-page qa-page qa-sf">
  <a class="qa-retour" href={nom ? hrefs.quai('service', nom) : hrefs.quai()}>← {nom ?? 'Vue d’ensemble'}</a>
  <header class="qa-tete-texte">
    <h2 class="v-titre qa-grand">{nom ? `Modifier ${nom}` : 'Nouveau service'}</h2>
    <p class="qa-sous">{nom ? 'Toute la définition est remplacée par ce formulaire (PUT /services/{name}).' : 'La définition est enregistrée telle quelle : rien n’est créé dans Docker avant le premier démarrage (image tirée, réseaux, volumes et conteneur créés).'}</p>
  </header>

  {#if !droits.administrer}
    <div class="v-empty"><Icon name="cadenas" size={28} /><p class="v-note">Déclarer ou modifier un service demande la permission quai:admin.</p></div>
  {:else if nom && !service}
    {#if failed}<div class="v-empty"><Icon name="alerte" size={28} /><p class="v-note">Le service « {nom} » n’a pas pu être lu.</p><button class="plbls-button plbls-button--compact plbls-button--contour" onclick={() => void load()}>Réessayer</button></div>{:else}<Loader />{/if}
  {:else}
    {#if service}
      <div class="plbls-alert" role="note">
        <p class="plbls-alert__titre">Ce que change l’enregistrement</p>
        <p class="plbls-alert__corps">Rien ne redémarre : les conteneurs en place gardent l’ancienne définition et apparaissent « pas à jour » jusqu’au prochain déploiement (onglet Déploiements de la fiche) ; un service sans conteneur prend la nouvelle définition à son prochain démarrage. Changer le tag ici ne déploie pas cette version. Le nom ne change pas. État voulu : {service.desired_state === 'running' ? 'démarré' : 'arrêté'}, changé par Démarrer et Arrêter sur la fiche.</p>
      </div>
    {/if}

    <details class="qa-carte qa-compose" open={creation && !repris}>
      <summary class="v-titre qa-petit-titre">Partir d’un docker compose</summary>
      <div class="qa-pile">
        <p class="v-note">Collez un compose entier ou le bloc d’un seul service : Quai le lit comme à l’import (ancres, <span class="v-mono">{'<<'}</span>, interpolation) et pré-remplit {nom ? 'ce formulaire, sauf le nom' : 'ce formulaire'} avec le service choisi. Rien n’est enregistré ni lu dans Docker.</p>
        <div class="plbls-field qa-large">
          <div class="qa-libelle"><label class="plbls-field__label" for="qa-sf-compose">Compose</label><label class="qa-fichier">Lire un fichier <input type="file" accept=".yml,.yaml,text/yaml" onchange={(e) => void lireFichierCompose(e)} /></label></div>
          <textarea id="qa-sf-compose" class="plbls-input v-mono qa-texte" rows="10" bind:value={compose} spellcheck="false" placeholder={'services:\n  redis:\n    image: redis:8-alpine'}></textarea>
        </div>
        <div class="qa-trois">
          <div class="plbls-field">
            <label class="plbls-field__label" for="qa-sf-compose-projet">Projet Compose</label>
            <input id="qa-sf-compose-projet" class="plbls-input v-mono" bind:value={projetCompose} placeholder="name: du compose" autocomplete="off" spellcheck="false" />
            <span class="plbls-field__aide">Préfixe des volumes et réseaux du projet (<span class="v-mono">projet_volume</span>) ; requis si le collage n’a pas de <span class="v-mono">name:</span>.</span>
          </div>
        </div>
        <details class="qa-sous-details">
          <summary>Valeurs pour l’interpolation (.env, facultatif)</summary>
          <div class="plbls-field qa-large">
            <label class="plbls-field__label" for="qa-sf-compose-env">.env</label>
            <textarea id="qa-sf-compose-env" class="plbls-input v-mono qa-texte" rows="4" bind:value={envCompose} spellcheck="false" placeholder="MEDIAS_NETWORK=medias"></textarea>
            <span class="plbls-field__aide">Résout les <span class="v-mono">{'${VAR}'}</span> des images, volumes, réseaux et ports. Dans la commande et les variables, une référence reste <span class="v-mono">{'${VAR}'}</span>, à mettre dans le coffre.</span>
          </div>
        </details>
        <div class="qa-actions-compose">
          <button type="button" class="plbls-button plbls-button--contour" disabled={lecture || !compose.trim()} onclick={() => void lireCompose()}>{lecture ? 'Lecture…' : 'Lire le compose'}</button>
          {#if creation}<button type="button" class="plbls-button plbls-button--discret" disabled={!compose.trim()} onclick={toutImporter}>Importer tout le compose (services, routes, coffre)</button>{/if}
        </div>
        {#if lectureCompose}
          {#if lectureCompose.env.errors.length}<p class="qa-faute">.env, ligne {lectureCompose.env.errors[0].line} : {lectureCompose.env.errors[0].message}</p>{/if}
          <ul class="qa-services-compose">
            {#each lectureCompose.services as x (x.compose_service)}
              {@const st = statutServiceImport(x)}
              <li>
                <div class="qa-service-compose">
                  <span class="v-mono"><strong>{x.compose_service}</strong>{x.definition ? ` · ${x.definition.image}:${x.definition.tag}` : ''}</span>
                  {#if creation && x.status !== 'error' && x.status !== 'new'}<span class="v-tag att">{x.name} existe déjà</span>{:else if x.status === 'error'}<span class="v-tag {st.tone}">{st.label}</span>{/if}
                  <button type="button" class="plbls-button plbls-button--compact" disabled={!x.definition || x.status === 'error'} aria-pressed={repris?.service === x.compose_service} onclick={() => reprendre(x)}>{repris?.service === x.compose_service ? 'Repris' : 'Pré-remplir'}</button>
                </div>
                {#each x.errors as e, i (i)}<p class="qa-faute">{e}</p>{/each}
              </li>
            {/each}
          </ul>
        {/if}
        {#if repris}
          {#if references.length}<p class="qa-avertir" role="status"><Icon name="cle" size={16} /> À mettre dans le coffre{nom ? ` de ${nom}` : ' du service'} (propre ou hérité de Communs) avant le démarrage : <span class="v-mono">{references.join(', ')}</span>.</p>{/if}
          {#each repris.remarques as r, i (i)}<p class="v-note">{r.field ? `${r.field} : ` : ''}{r.message}</p>{/each}
        {/if}
      </div>
    </details>

    <form class="qa-pile" novalidate onsubmit={(e) => { e.preventDefault(); void enregistrer() }}>
      <section class="qa-carte qa-pile" aria-labelledby="qa-sf-image">
        <h3 id="qa-sf-image" class="v-titre qa-petit-titre">Image</h3>
        <div class="qa-trois">
          <div class="plbls-field">
            <label class="plbls-field__label" for="qa-sf-nom">Nom</label>
            <input id="qa-sf-nom" class="plbls-input v-mono" bind:value={f.nom} readonly={!creation} aria-invalid={enErreur('nom')} aria-describedby="qa-sf-nom-aide" autocomplete="off" spellcheck="false" placeholder="estompe-web" />
            <span class="plbls-field__aide" id="qa-sf-nom-aide">{creation ? 'a-z, 0-9 et « - », 48 caractères au plus ; il ne change plus ensuite.' : 'Le nom d’un service ne change pas.'}</span>
          </div>
          <div class="plbls-field">
            <label class="plbls-field__label" for="qa-sf-image-nom">Image</label>
            <input id="qa-sf-image-nom" class="plbls-input v-mono" bind:value={f.image} aria-invalid={enErreur('image')} autocomplete="off" spellcheck="false" placeholder="ghcr.io/plblsfr/web" />
          </div>
          <div class="plbls-field">
            <label class="plbls-field__label" for="qa-sf-tag">Tag</label>
            <input id="qa-sf-tag" class="plbls-input v-mono" bind:value={f.tag} aria-invalid={enErreur('tag')} autocomplete="off" spellcheck="false" placeholder="v1.0.0" />
          </div>
        </div>
        {@render fautes('nom')}{@render fautes('image')}{@render fautes('tag')}
      </section>

      <section class="qa-carte qa-pile" aria-labelledby="qa-sf-reseau">
        <h3 id="qa-sf-reseau" class="v-titre qa-petit-titre">Réseaux et ports</h3>
        <fieldset class="qa-groupe">
          <legend>Réseaux Docker</legend>
          <p class="v-note">Le service y est joignable sous son nom. Un réseau absent est créé au démarrage, un réseau existant est rejoint.</p>
          {@render textes(f.reseaux, 'Réseau', 'plbls', 'qa-sf-reseaux')}
          <datalist id="qa-sf-reseaux">{#each reseauxConnus as r (r)}<option value={r}></option>{/each}</datalist>
          {@render ajouter('Ajouter un réseau', () => f.reseaux.push(''))}
          {@render fautes('reseaux')}
        </fieldset>
        <fieldset class="qa-groupe">
          <legend>Ports publiés sur l’hôte</legend>
          <p class="v-note">Sur 127.0.0.1 si l’adresse est vide. Un domaine public passe plutôt par le proxy (onglet Domaines de la fiche) ; aucun port en bleu-vert.</p>
          {#each f.ports as p, i (i)}
            <div class="qa-ligne">
              <input class="plbls-input v-mono qa-ip" aria-label="Adresse du port {i + 1}" bind:value={p.ip} placeholder={DEFAUTS.ip} autocomplete="off" spellcheck="false" />
              <input class="plbls-input v-mono qa-num" type="number" min="1" max="65535" aria-label="Port de l’hôte {i + 1}" bind:value={p.host} placeholder="hôte" />
              <span aria-hidden="true">→</span>
              <input class="plbls-input v-mono qa-num" type="number" min="1" max="65535" aria-label="Port du conteneur {i + 1}" bind:value={p.container} placeholder="conteneur" />
              <select class="plbls-select" aria-label="Protocole du port {i + 1}" bind:value={p.protocol}><option value="tcp">tcp</option><option value="udp">udp</option></select>
              {@render retirer(`Retirer le port ${p.host ?? i + 1}`, () => f.ports.splice(i, 1))}
            </div>
          {/each}
          {@render ajouter('Ajouter un port', () => f.ports.push({ ip: '', host: null, container: null, protocol: 'tcp', host_end: null, container_end: null }))}
          {@render fautes('ports')}
        </fieldset>
      </section>

      <section class="qa-carte qa-pile" aria-labelledby="qa-sf-env">
        <h3 id="qa-sf-env" class="v-titre qa-petit-titre">Variables non secrètes</h3>
        <div class="qa-rappel" role="note">
          <Icon name="cle" size={18} />
          <p>Les secrets vont dans le coffre, jamais ici : <a href={lienCoffre}>Variables et secrets{nom ? ` de ${nom}` : ''}</a> les injecte en variable ou en fichier. <span class="v-mono">{'${VAR}'}</span> dans une valeur ou dans la commande est remplacé par la valeur du coffre à la création du conteneur ; <span class="v-mono">$$</span> donne un <span class="v-mono">$</span>.</p>
        </div>
        {#each f.env as l, i (i)}
          <div class="qa-ligne">
            <input class="plbls-input v-mono qa-cle" aria-label="Nom de la variable {i + 1}" bind:value={l.cle} placeholder="RUST_LOG" autocomplete="off" spellcheck="false" />
            <span aria-hidden="true">=</span>
            <input class="plbls-input v-mono grow" aria-label="Valeur de {l.cle || `la variable ${i + 1}`}" bind:value={l.valeur} placeholder="info" autocomplete="off" spellcheck="false" />
            {@render retirer(`Retirer ${l.cle || `la variable ${i + 1}`}`, () => f.env.splice(i, 1))}
          </div>
        {/each}
        {@render ajouter('Ajouter une variable', () => f.env.push({ cle: '', valeur: '' }))}
        {#if secretes.length}<p class="qa-avertir" role="status"><Icon name="alerte" size={16} /> {secretes.join(', ')} {secretes.length > 1 ? 'ont' : 'a'} un nom de secret : à mettre dans le coffre, et ici une référence <span class="v-mono">{`\${${secretes[0]}}`}</span> si besoin.</p>{/if}
        {@render fautes('env')}
      </section>

      <section class="qa-carte qa-pile" aria-labelledby="qa-sf-volumes">
        <h3 id="qa-sf-volumes" class="v-titre qa-petit-titre">Volumes</h3>
        <p class="v-note">Source : un volume nommé (créé au démarrage s’il manque) ou un chemin absolu de l’hôte, jamais / ni le socket Docker.{f.strategie === 'bleu-vert' ? ' En bleu-vert, un volume en écriture doit être « Partagé entre versions » (cache, fichiers temporaires, SQLite) : jamais les fichiers d’un serveur de base de données (PostgreSQL, Redis, MySQL).' : ''}</p>
        {#each f.volumes as v, i (i)}
          <div class="qa-ligne">
            <input class="plbls-input v-mono grow" aria-label="Source du volume {i + 1}" bind:value={v.source} list="qa-sf-volumes-connus" placeholder="web-data ou /srv/web" autocomplete="off" spellcheck="false" />
            <span aria-hidden="true">→</span>
            <input class="plbls-input v-mono grow" aria-label="Point de montage du volume {i + 1}" bind:value={v.target} placeholder="/data" autocomplete="off" spellcheck="false" />
            <label class="plbls-checkbox">
              <input class="plbls-checkbox__input" type="checkbox" bind:checked={v.read_only} />
              <span class="plbls-checkbox__case"></span>
              <span class="plbls-checkbox__texte">Lecture seule</span>
            </label>
            {#if f.strategie === 'bleu-vert' && !v.read_only}
              <label class="plbls-checkbox" title="Deux versions du service le montent pendant la bascule : jamais pour une base de données">
                <input class="plbls-checkbox__input" type="checkbox" bind:checked={v.shared} />
                <span class="plbls-checkbox__case"></span>
                <span class="plbls-checkbox__texte">Partagé entre versions</span>
              </label>
            {/if}
            {@render retirer(`Retirer le volume ${v.target || i + 1}`, () => f.volumes.splice(i, 1))}
          </div>
        {/each}
        <datalist id="qa-sf-volumes-connus">{#each volumesConnus as v (v)}<option value={v}></option>{/each}</datalist>
        {@render ajouter('Ajouter un volume', () => f.volumes.push({ source: '', target: '' }))}
        {@render fautes('volumes')}
      </section>

      {#if imagePostgres(f.image) || dump || dumpChoisi}
        <section class="qa-carte qa-pile" aria-labelledby="qa-sf-dump">
          <h3 id="qa-sf-dump" class="v-titre qa-petit-titre">Base PostgreSQL : dump d’initialisation</h3>
          <p class="v-note">Au premier démarrage sur un volume de données vide, l’image officielle de PostgreSQL rejoue ce dump en <span class="v-mono">POSTGRES_USER</span>. Un <span class="v-mono">pg_dumpall</span> recrée toutes les bases, les rôles et leurs mots de passe (le hash est copié, le superutilisateur reprend aussi celui du dump) ; un <span class="v-mono">pg_dump</span> texte, une seule base. Fichier <span class="v-mono">.sql</span> ou <span class="v-mono">.sql.gz</span>, pas le format custom (<span class="v-mono">-Fc</span>). Ignoré si le volume contient déjà une base.</p>
          {#if dump}
            <dl class="qa-def-dump">
              <dt>Fichier</dt><dd class="v-mono">{dump.filename} · {taille(dump.size)}{dump.format === 'gzip' ? ' · gzip' : ''}</dd>
              <dt>Envoyé</dt><dd>{dateHeure(dump.uploaded_at)} par {dump.uploaded_by}</dd>
              <dt>Monté</dt><dd class="v-mono">{dump.mounted_at}</dd>
            </dl>
          {:else if dumpChoisi}
            <p class="v-mono">{dumpChoisi.name} · {taille(dumpChoisi.size)} <span class="v-note">· envoyé après la création du service</span></p>
          {/if}
          <div class="qa-actions-compose">
            <label class="plbls-button plbls-button--contour qa-envoi" class:qa-occupe={envoiDump}>
              {envoiDump ? 'Envoi…' : dump || dumpChoisi ? 'Remplacer le dump' : 'Choisir un dump'}
              <input type="file" accept=".sql,.gz,application/sql,application/gzip" disabled={envoiDump} onchange={choisirDump} />
            </label>
            {#if dump}<button type="button" class="plbls-button plbls-button--discret" onclick={() => void supprimerDump()}>Supprimer</button>{/if}
            {#if dumpChoisi && !nom}<button type="button" class="plbls-button plbls-button--discret" onclick={() => (dumpChoisi = null)}>Retirer</button>{/if}
          </div>
          <p class="qa-avertir" role="note"><Icon name="alerte" size={16} /> Stratégie Recréation, jamais deux conteneurs sur les fichiers de la base. Ne pas régler <span class="v-mono">POSTGRES_DB</span> sur une base du dump. Si la restauration échoue, le dossier de données est déjà initialisé : le vider avant de redémarrer. Une fois la base créée, supprimer le dump.</p>
        </section>
      {/if}

      <section class="qa-carte qa-pile" aria-labelledby="qa-sf-sante">
        <h3 id="qa-sf-sante" class="v-titre qa-petit-titre">Healthcheck</h3>
        <div class="plbls-field">
          <label class="plbls-field__label" for="qa-sf-sonde">Type</label>
          <select id="qa-sf-sonde" class="plbls-select" bind:value={f.sonde.genre} aria-invalid={enErreur('sonde')}>
            {#each GENRES_SONDE as g (g.id)}<option value={g.id}>{g.label}</option>{/each}
          </select>
        </div>
        {#if f.sonde.genre === 'HTTP' || f.sonde.genre === 'TCP'}
          <p class="v-note">Quai sonde le conteneur depuis l’hôte, à son adresse IP : aucun outil n’est requis dans l’image.{f.sonde.genre === 'HTTP' ? ' Réponse 2xx ou 3xx attendue.' : ''}</p>
          <div class="qa-trois">
            <div class="plbls-field"><label class="plbls-field__label" for="qa-sf-sonde-port">Port du conteneur</label><input id="qa-sf-sonde-port" class="plbls-input v-mono" type="number" min="1" max="65535" bind:value={f.sonde.port} /></div>
            {#if f.sonde.genre === 'HTTP'}<div class="plbls-field"><label class="plbls-field__label" for="qa-sf-sonde-chemin">Chemin</label><input id="qa-sf-sonde-chemin" class="plbls-input v-mono" bind:value={f.sonde.chemin} placeholder="/" autocomplete="off" spellcheck="false" /></div>{/if}
          </div>
        {:else if f.sonde.genre !== 'aucun'}
          <p class="v-note">{f.sonde.genre === 'CMD' ? 'Commande lancée dans le conteneur par Docker, un argument par ligne.' : 'Une ligne passée à sh -c dans le conteneur par Docker.'} Code 0 : en bonne santé.</p>
          {@render textes(f.sonde.arguments, 'Argument', f.sonde.genre === 'CMD' ? 'curl' : 'pg_isready -U postgres')}
          {#if f.sonde.genre === 'CMD'}{@render ajouter('Ajouter un argument', () => f.sonde.arguments.push(''))}{/if}
        {/if}
        {#if f.sonde.genre !== 'aucun'}
          <div class="qa-quatre">
            <div class="plbls-field"><label class="plbls-field__label" for="qa-sf-int">Intervalle (s)</label><input id="qa-sf-int" class="plbls-input" type="number" min="1" bind:value={f.sonde.interval_s} placeholder={String(DEFAUTS.interval_s)} /></div>
            <div class="plbls-field"><label class="plbls-field__label" for="qa-sf-delai">Délai (s)</label><input id="qa-sf-delai" class="plbls-input" type="number" min="1" bind:value={f.sonde.timeout_s} placeholder={String(DEFAUTS.timeout_s)} /></div>
            <div class="plbls-field"><label class="plbls-field__label" for="qa-sf-essais">Échecs de suite</label><input id="qa-sf-essais" class="plbls-input" type="number" min="1" max="100" bind:value={f.sonde.retries} placeholder={String(DEFAUTS.retries)} /></div>
            <div class="plbls-field"><label class="plbls-field__label" for="qa-sf-debut">Démarrage (s)</label><input id="qa-sf-debut" class="plbls-input" type="number" min="0" bind:value={f.sonde.start_period_s} placeholder={String(DEFAUTS.start_period_s)} /></div>
          </div>
          <p class="v-note">Vide : valeur par défaut. Pendant le démarrage, les échecs ne comptent pas.</p>
        {/if}
        {@render fautes('sonde')}
      </section>

      <section class="qa-carte qa-pile" aria-labelledby="qa-sf-deploiement">
        <h3 id="qa-sf-deploiement" class="v-titre qa-petit-titre">Déploiement</h3>
        <fieldset class="qa-groupe">
          <legend>Stratégie</legend>
          <label class="qa-choix"><input type="radio" name="qa-sf-strategie" value="recreation" bind:group={f.strategie} /><span><strong>Recréation</strong> · l’ancien conteneur est arrêté puis le nouveau démarre : courte coupure, ports publiés possibles.</span></label>
          <label class="qa-choix"><input type="radio" name="qa-sf-strategie" value="bleu-vert" bind:group={f.strategie} /><span><strong>Bleu-vert</strong> · le nouveau démarre à côté, le proxy bascule une fois sa santé vérifiée, puis l’ancien est drainé : sans coupure, sans port publié, volumes en lecture seule ou partagés entre versions. Jamais pour une base de données.</span></label>
          {@render fautes('strategie')}
        </fieldset>
        {#if creation}
          {#if droits.piloter}
            <fieldset class="qa-groupe">
              <legend>État voulu après la création</legend>
              <label class="qa-choix"><input type="radio" name="qa-sf-etat" value={false} bind:group={demarrer} /><span><strong>Arrêté</strong> · à démarrer depuis la fiche, par exemple après avoir rempli le coffre.</span></label>
              <label class="qa-choix"><input type="radio" name="qa-sf-etat" value={true} bind:group={demarrer} /><span><strong>Démarré</strong> · Quai tire l’image et démarre le service aussitôt après la création.</span></label>
            </fieldset>
          {:else}
            <p class="v-note">Le service est créé arrêté ; le démarrer demande la permission quai:operate.</p>
          {/if}
        {/if}
      </section>

      <details class="qa-carte qa-avance" bind:open={avance}>
        <summary><span class="v-titre qa-petit-titre">Avancé</span> <span class="v-note">commande, redémarrage, délais, plages de ports, durcissement, fichiers, dépendances</span></summary>
        <div class="qa-pile qa-avance-corps">
          <fieldset class="qa-groupe">
            <legend>Commande</legend>
            <p class="v-note">Remplace celle de l’image, un argument par ligne ; aucune ligne : celle de l’image.</p>
            {@render textes(f.commande, 'Argument de la commande', '')}
            {@render ajouter('Ajouter un argument', () => f.commande.push(''))}
            {@render fautes('commande')}
          </fieldset>

          <div class="qa-trois">
            <div class="plbls-field">
              <label class="plbls-field__label" for="qa-sf-restart">Redémarrage par Docker</label>
              <select id="qa-sf-restart" class="plbls-select" bind:value={f.redemarrage}>{#each REDEMARRAGES as r (r.id)}<option value={r.id}>{r.label}</option>{/each}</select>
            </div>
            <div class="plbls-field">
              <label class="plbls-field__label" for="qa-sf-arret">Délai d’arrêt (s)</label>
              <input id="qa-sf-arret" class="plbls-input" type="number" min="0" max="600" bind:value={f.delai_arret_s} placeholder={String(DEFAUTS.delai_arret_s)} aria-describedby="qa-sf-arret-aide" />
              <span class="plbls-field__aide" id="qa-sf-arret-aide">SIGTERM puis SIGKILL après ce délai ; 600 au plus.</span>
            </div>
            <div class="plbls-field">
              <label class="plbls-field__label" for="qa-sf-drain">Délai de drainage (s)</label>
              <input id="qa-sf-drain" class="plbls-input" type="number" min="0" max="3600" bind:value={f.delai_drainage_s} placeholder={String(DEFAUTS.delai_drainage_s)} aria-describedby="qa-sf-drain-aide" />
              <span class="plbls-field__aide" id="qa-sf-drain-aide">Bleu-vert : attente des requêtes en cours avant l’arrêt de l’ancien conteneur ; 3600 au plus.</span>
            </div>
          </div>
          {@render fautes('delais')}

          <fieldset class="qa-groupe">
            <legend>Plages de ports</legend>
            {#if !f.ports.length}
              <p class="v-note">Ajoutez d’abord un port publié : une plage en donne la fin sur l’hôte et dans le conteneur (même longueur, 1000 ports au plus).</p>
            {:else}
              {#each f.ports as p, i (i)}
                <div class="qa-ligne">
                  <span class="v-mono qa-plage">{p.host ?? '?'} → {p.container ?? '?'}/{p.protocol ?? 'tcp'}</span>
                  <input class="plbls-input v-mono qa-num" type="number" min="1" max="65535" aria-label="Fin de plage sur l’hôte, port {i + 1}" bind:value={p.host_end} placeholder="fin hôte" />
                  <input class="plbls-input v-mono qa-num" type="number" min="1" max="65535" aria-label="Fin de plage dans le conteneur, port {i + 1}" bind:value={p.container_end} placeholder="fin conteneur" />
                </div>
              {/each}
              <p class="v-note">Vide : un seul port.</p>
            {/if}
          </fieldset>

          <fieldset class="qa-groupe">
            <legend>Durcissement</legend>
            <div class="qa-deux">
              <div class="qa-pile">
                <span class="plbls-field__label">Capacités retirées (cap_drop)</span>
                {@render textes(f.cap_drop, 'Capacité retirée', 'ALL')}
                {@render ajouter('Ajouter', () => f.cap_drop.push(''))}
              </div>
              <div class="qa-pile">
                <span class="plbls-field__label">Capacités ajoutées (cap_add)</span>
                {@render textes(f.cap_add, 'Capacité ajoutée', 'NET_BIND_SERVICE')}
                {@render ajouter('Ajouter', () => f.cap_add.push(''))}
              </div>
            </div>
            <label class="plbls-checkbox">
              <input class="plbls-checkbox__input" type="checkbox" bind:checked={f.sans_nouveaux_privileges} />
              <span class="plbls-checkbox__case"></span>
              <span class="plbls-checkbox__texte">no-new-privileges (aucune élévation par setuid)</span>
            </label>
            <label class="plbls-checkbox">
              <input class="plbls-checkbox__input" type="checkbox" bind:checked={f.racine_lecture_seule} />
              <span class="plbls-checkbox__case"></span>
              <span class="plbls-checkbox__texte">Racine en lecture seule (read_only)</span>
            </label>
            <div class="qa-pile">
              <span class="plbls-field__label">tmpfs</span>
              {@render textes(f.tmpfs, 'tmpfs', '/tmp:size=64m,mode=1777')}
              {@render ajouter('Ajouter un tmpfs', () => f.tmpfs.push(''))}
            </div>
            <div class="plbls-field">
              <label class="plbls-field__label" for="qa-sf-user">Utilisateur</label>
              <input id="qa-sf-user" class="plbls-input v-mono" bind:value={f.utilisateur} placeholder="1000:1000" autocomplete="off" spellcheck="false" aria-describedby="qa-sf-user-aide" />
              <span class="plbls-field__aide" id="qa-sf-user-aide">uid, uid:gid ou nom ; vide : celui de l’image.</span>
            </div>
            {@render fautes('durcissement')}
          </fieldset>

          <fieldset class="qa-groupe">
            <legend>Fichiers de configuration</legend>
            <p class="v-note">Non secrets, montés en lecture seule (1 Mio et 32 fichiers au plus). Un secret va dans le coffre, injecté en fichier.</p>
            {#each f.fichiers as x, i (i)}
              <div class="qa-fichier">
                <div class="qa-ligne">
                  <input class="plbls-input v-mono grow" aria-label="Chemin du fichier {i + 1}" bind:value={x.target} placeholder="/etc/app/config.toml" autocomplete="off" spellcheck="false" />
                  <input class="plbls-input v-mono qa-mode" aria-label="Mode octal du fichier {i + 1}" bind:value={x.mode} placeholder={DEFAUTS.mode} inputmode="numeric" autocomplete="off" />
                  {@render retirer(`Retirer le fichier ${x.target || i + 1}`, () => f.fichiers.splice(i, 1))}
                </div>
                <textarea class="plbls-textarea v-mono qa-contenu" rows="5" aria-label="Contenu de {x.target || `fichier ${i + 1}`}" bind:value={x.content} spellcheck="false"></textarea>
              </div>
            {/each}
            {@render ajouter('Ajouter un fichier', () => f.fichiers.push({ target: '', content: '', mode: '' }))}
            {@render fautes('fichiers')}
          </fieldset>

          <fieldset class="qa-groupe">
            <legend>Dépendances</legend>
            <p class="v-note">Démarrées avant ce service, dans l’ordre ; « en bonne santé » attend leur healthcheck (300 s au plus).</p>
            {#each f.dependances as x, i (i)}
              <div class="qa-ligne">
                <input class="plbls-input v-mono grow" aria-label="Service requis {i + 1}" bind:value={x.service} list="qa-sf-services" placeholder="postgres" autocomplete="off" spellcheck="false" />
                <select class="plbls-select" aria-label="Condition de {x.service || `la dépendance ${i + 1}`}" bind:value={x.condition}><option value="started">démarré</option><option value="healthy">en bonne santé</option></select>
                {@render retirer(`Retirer ${x.service || `la dépendance ${i + 1}`}`, () => f.dependances.splice(i, 1))}
              </div>
            {/each}
            <datalist id="qa-sf-services">{#each services as s (s)}<option value={s}></option>{/each}</datalist>
            {@render ajouter('Ajouter une dépendance', () => f.dependances.push({ service: '', condition: 'started' }))}
            {@render fautes('dependances')}
          </fieldset>
          {#if f.origine}<p class="v-note">Origine Compose : <span class="v-mono">{f.origine.project}/{f.origine.service}</span>, gardée telle quelle.</p>{/if}
        </div>
      </details>

      <details class="qa-carte qa-json">
        <summary>Aperçu de la définition envoyée (JSON)</summary>
        <pre class="qa-console">{apercu}</pre>
      </details>

      {#if de('general').length}<div class="plbls-alert plbls-alert--erreur" role="alert"><p class="plbls-alert__titre">Refusé par Quai</p>{#each de('general') as e, i (i)}<p class="plbls-alert__corps">{e.message}</p>{/each}</div>{/if}
      {#if erreurs.length}<p class="v-note qa-faute">{erreurs.length > 1 ? `${erreurs.length} points à corriger` : 'Un point à corriger'} : voir {erreurs.length > 1 ? 'les messages' : 'le message'} sous les champs.</p>{/if}
      <div class="qa-pied">
        <a class="plbls-button plbls-button--contour" href={nom ? hrefs.quai('service', nom) : hrefs.quai()}>Annuler</a>
        <button type="submit" class="plbls-button" disabled={busy}>{busy ? 'Envoi…' : nom ? 'Enregistrer la définition' : demarrer && droits.piloter ? 'Créer et démarrer' : 'Créer le service'}</button>
      </div>
    </form>
  {/if}
</div>

<style>
  .qa-retour { font-size: 14px; color: var(--rose-texte); text-decoration: none; }
  .qa-retour:hover { text-decoration: underline; }
  .qa-sf { max-width: 960px; }
  .qa-tete-texte { display: flex; flex-direction: column; gap: 6px; max-width: 720px; }
  .qa-grand { font-size: clamp(28px, 5vw, 40px); overflow-wrap: anywhere; }
  .qa-sous { margin: 0; color: var(--encre-2); font-size: 15px; line-height: 1.5; }
  .qa-pile { display: flex; flex-direction: column; gap: var(--espace-3); min-width: 0; }
  .qa-pile p { margin: 0; }
  .qa-compose summary { cursor: pointer; }
  .qa-compose[open] > summary { margin-bottom: var(--espace-3); }
  .qa-sous-details summary { cursor: pointer; font-size: 14px; color: var(--encre-2); }
  .qa-sous-details[open] > summary { margin-bottom: var(--espace-2); }
  .qa-large { max-width: none; }
  .qa-texte { width: 100%; box-sizing: border-box; min-height: 0; padding: 10px 12px; font-size: 13px; line-height: 1.6; resize: vertical; }
  .qa-libelle { display: flex; flex-wrap: wrap; gap: var(--espace-2); justify-content: space-between; align-items: baseline; }
  .qa-fichier { font-size: 13px; color: var(--rose-texte); cursor: pointer; }
  .qa-fichier input { position: absolute; width: 1px; height: 1px; opacity: 0; }
  .qa-fichier:focus-within { box-shadow: var(--anneau); border-radius: var(--r-s); }
  .qa-envoi { position: relative; cursor: pointer; }
  .qa-envoi input { position: absolute; width: 1px; height: 1px; opacity: 0; }
  .qa-envoi:focus-within { box-shadow: var(--anneau); }
  .qa-occupe { opacity: 0.6; pointer-events: none; }
  .qa-def-dump { display: grid; grid-template-columns: max-content 1fr; gap: 4px var(--espace-3); margin: 0; font-size: 14px; }
  .qa-def-dump dt { color: var(--encre-2); }
  .qa-def-dump dd { margin: 0; overflow-wrap: anywhere; }
  .qa-actions-compose { display: flex; flex-wrap: wrap; gap: var(--espace-2); }
  .qa-services-compose { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .qa-services-compose li { padding: 8px 0; border-top: 1px solid var(--trait); }
  .qa-service-compose { display: flex; flex-wrap: wrap; gap: var(--espace-2); align-items: center; justify-content: space-between; overflow-wrap: anywhere; }
  .qa-service-compose .v-mono { flex: 1 1 240px; min-width: 0; font-size: 13px; }
  .qa-trois { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(220px, 100%), 1fr)); gap: var(--espace-3); }
  .qa-deux { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(260px, 100%), 1fr)); gap: var(--espace-4); }
  .qa-quatre { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(140px, 100%), 1fr)); gap: var(--espace-3); }
  .qa-trois .plbls-field, .qa-quatre .plbls-field { max-width: none; min-width: 0; }
  .qa-trois input, .qa-quatre input { width: 100%; box-sizing: border-box; }
  .qa-sf input[readonly] { background: var(--papier-2); color: var(--encre-2); }
  .qa-groupe { margin: 0; padding: 0; border: 0; display: flex; flex-direction: column; gap: var(--espace-3); min-width: 0; }
  .qa-groupe legend { margin-bottom: var(--espace-2); padding: 0; font-weight: 600; font-size: 15px; }
  .qa-ligne { display: flex; flex-wrap: wrap; gap: var(--espace-2); align-items: center; min-width: 0; }
  .qa-ligne > input.grow { flex: 1 1 180px; min-width: 0; }
  .qa-ligne > span[aria-hidden] { color: var(--gris); }
  .qa-ip { flex: 0 1 150px; min-width: 0; }
  .qa-num { flex: 0 1 120px; min-width: 90px; }
  .qa-cle { flex: 1 1 160px; min-width: 0; }
  .qa-mode { flex: 0 0 96px; width: 96px; min-width: 0; }
  .qa-plage { flex: 0 1 180px; font-size: 13px; color: var(--encre-2); }
  .qa-fichier { display: flex; flex-direction: column; gap: var(--espace-2); padding-bottom: var(--espace-3); border-bottom: 1px solid var(--trait); }
  .qa-contenu { width: 100%; box-sizing: border-box; font-size: 13px; }
  .qa-retirer { flex: none; width: 40px; height: 40px; display: grid; place-items: center; border: 0; border-radius: var(--r-s); background: transparent; color: var(--gris); cursor: pointer; }
  .qa-retirer:hover { color: var(--danger); }
  .qa-retirer:focus-visible { outline: none; box-shadow: var(--anneau); }
  .qa-gauche { align-self: flex-start; }
  .qa-choix { display: flex; gap: var(--espace-2); align-items: flex-start; font-size: 14px; line-height: 1.5; cursor: pointer; }
  .qa-choix input { margin-top: 4px; }
  .qa-rappel { display: flex; gap: var(--espace-3); align-items: flex-start; padding: 12px 16px; border-radius: var(--r); background: var(--info-fond); color: var(--info); font-size: 14px; line-height: 1.5; }
  .qa-rappel a { color: inherit; font-weight: 600; }
  .qa-avertir { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; padding: 10px 14px; border-radius: var(--r); background: var(--attention-fond); color: var(--attention); font-size: 13px; }
  .qa-faute { margin: 0; color: var(--danger); font-size: 13px; }
  .qa-avance summary, .qa-json summary { cursor: pointer; display: flex; flex-wrap: wrap; gap: var(--espace-2); align-items: baseline; }
  .qa-json summary { font-size: 14px; color: var(--encre-2); }
  .qa-avance-corps { margin-top: var(--espace-4); gap: var(--espace-6); }
  .qa-json pre { margin: var(--espace-3) 0 0; white-space: pre-wrap; overflow-wrap: anywhere; }
  .qa-pied { display: flex; flex-wrap: wrap; gap: var(--espace-2); align-items: center; justify-content: flex-end; }
  @media (max-width: 560px) { .qa-ligne > span[aria-hidden] { display: none; } }
</style>
