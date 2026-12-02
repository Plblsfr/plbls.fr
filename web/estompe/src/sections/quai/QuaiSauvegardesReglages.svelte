<script lang="ts">
  import Icon from '../../components/Icon.svelte'
  import Loader from '../../components/Loader.svelte'
  import Modal from '../../components/Modal.svelte'
  import { confirmer } from '../../lib/confirm.svelte'
  import { hrefs } from '../../lib/route.svelte'
  import { notify } from '../../lib/ui'
  import {
    contenuCible, corpsCible, corpsDestination, dateHeure, formCible, formDestination, nomGenreCible, planificationLisible, quaiApi, retentionLisible, validerCible, validerDestination,
    type CibleSauvegarde, type DestinationSauvegarde, type DroitsQuai, type FormCible, type FormDestination, type GenreCible,
  } from './quai'

  let { droits }: { droits: DroitsQuai } = $props()

  let destination = $state.raw<DestinationSauvegarde | null>(null)
  let cibles = $state.raw<CibleSauvegarde[]>([])
  let portees = $state.raw<string[]>([])
  let failed = $state(false)
  let busy = $state('')
  let form = $state<FormDestination>(formDestination())
  let importer = $state(false)
  let erreursDestination = $state<string[]>([])
  let cle = $state('')
  let edition = $state<FormCible | null>(null)
  let erreursCible = $state<string[]>([])

  const GENRES: GenreCible[] = ['postgres', 'volumes', 'etat']

  async function load() {
    try {
      const [d, c] = await Promise.all([quaiApi.destination(), quaiApi.cibles()])
      destination = d
      cibles = c.targets
      form = formDestination(d)
      failed = false
    } catch (e) { failed = true; notify.error(e, 'Les réglages des backups sont indisponibles') }
    quaiApi.coffre().then((c) => (portees = c.scopes.map((s) => s.scope)), () => {})
  }
  $effect(() => { if (droits.administrer) void load() })

  async function enregistrerDestination() {
    if (!destination) return
    erreursDestination = validerDestination(form, destination.configured)
    if (erreursDestination.length) return
    const corps = corpsDestination(form)
    if (corps.backup_key && destination.configured) {
      const ok = await confirmer({ titre: 'Importer cette clé de backup ?', message: 'La clé en place est remplacée par celle saisie, qui doit correspondre au dépôt S3 (sinon rien n’est enregistré). Gardez la copie de secours de la clé en place avant de continuer.', action: 'Importer la clé', destructif: true })
      if (!ok) return
    }
    busy = 'destination'
    try {
      const r = await quaiApi.configurerDestination(corps)
      destination = r.destination
      form = formDestination(r.destination)
      importer = false
      notify.ok(`${r.repository === 'created' ? 'Dépôt créé' : 'Dépôt existant reconnu'}${r.imported_key ? ', clé de backup importée' : ''} · ${r.snapshots} ${r.snapshots > 1 ? 'instantanés' : 'instantané'}.`)
    } catch (e) { notify.error(e, 'La destination n’a pas pu être enregistrée') } finally { busy = '' }
  }

  async function lireCle() {
    const ok = await confirmer({
      titre: 'Afficher la clé de backup ?',
      message: 'La clé de backup va s’afficher en clair, une seule fois : copiez-la dans un endroit sûr, à part de la clé maîtresse et de la sauvegarde de quai.db. Sans elle, les backups sont illisibles. La lecture est inscrite au journal d’audit.',
      action: 'Afficher la clé',
    })
    if (!ok) return
    busy = 'cle'
    try { cle = (await quaiApi.revelerCleBackup()).backup_key } catch (e) { notify.error(e, 'La clé de backup n’a pas pu être lue') } finally { busy = '' }
  }

  const copierCle = () => navigator.clipboard.writeText(cle).then(() => notify.ok('Clé de backup copiée.'), () => notify.fail('Copie impossible.'))

  function ouvrir(c?: CibleSauvegarde) {
    edition = formCible(c)
    erreursCible = []
  }

  async function enregistrerCible() {
    if (!edition) return
    erreursCible = validerCible(edition)
    if (erreursCible.length) return
    const corps = corpsCible(edition)
    busy = 'cible'
    try {
      const c = edition.id === null ? await quaiApi.creerCible(corps) : await quaiApi.modifierCible(edition.id, corps)
      notify.ok(edition.id === null ? `Cible ${c.name} créée.` : `Cible ${c.name} modifiée.`)
      edition = null
      cibles = (await quaiApi.cibles()).targets
    } catch (e) { notify.error(e, 'La cible n’a pas pu être enregistrée') } finally { busy = '' }
  }

  async function supprimer(c: CibleSauvegarde) {
    const ok = await confirmer({ titre: `Supprimer la cible ${c.name} ?`, message: 'Plus aucun backup de cette cible ne sera lancé. Ses instantanés restent dans le dépôt et restent restaurables ; l’historique des exécutions est gardé.', action: 'Supprimer la cible', destructif: true })
    if (!ok) return
    busy = `s${c.id}`
    try {
      await quaiApi.supprimerCible(c.id)
      notify.ok(`Cible ${c.name} supprimée.`)
      cibles = cibles.filter((x) => x.id !== c.id)
    } catch (e) { notify.error(e, 'La cible n’a pas pu être supprimée') } finally { busy = '' }
  }
</script>

<div class="film-page qa-page qa-reglages">
  <a class="qa-retour" href={hrefs.quai('backups')}>← Backups</a>
  <header class="qa-tete-texte">
    <h2 class="v-titre qa-grand">Réglages des backups</h2>
    <p class="qa-sous">Destination S3, clé de backup et cibles. Tout est chiffré avant l’envoi ; la clé maîtresse du coffre n’est jamais envoyée.</p>
  </header>

  {#if !droits.administrer}
    <div class="v-empty"><Icon name="cadenas" size={28} /><p class="v-note">Ces réglages demandent la permission quai:admin.</p></div>
  {:else if !destination}
    {#if failed}<div class="v-empty"><Icon name="alerte" size={28} /><p class="v-note">Les réglages n’ont pas pu être lus.</p><button class="plbls-button plbls-button--compact plbls-button--contour" onclick={() => void load()}>Réessayer</button></div>{:else}<Loader />{/if}
  {:else}
    <div class="qa-reglages-grille">
      <form class="qa-carte qa-pile" onsubmit={(e) => { e.preventDefault(); void enregistrerDestination() }}>
        <h3 class="v-titre qa-petit-titre">Destination</h3>
        <p class="v-note">Stockage objet compatible S3, adressage par chemin. L’accès est testé avant d’enregistrer : le dépôt est créé sous le préfixe s’il est vide, sinon Quai vérifie que la clé de backup lui correspond.</p>
        <div class="plbls-field plbls-field--large">
          <label class="plbls-field__label" for="qa-d-endpoint">Endpoint</label>
          <input id="qa-d-endpoint" class="plbls-input v-mono" bind:value={form.endpoint} placeholder="https://s3.gra.io.cloud.ovh.net" autocomplete="off" spellcheck="false" />
        </div>
        <div class="qa-deux">
          <div class="plbls-field"><label class="plbls-field__label" for="qa-d-region">Région</label><input id="qa-d-region" class="plbls-input v-mono" bind:value={form.region} placeholder="gra" autocomplete="off" spellcheck="false" /></div>
          <div class="plbls-field"><label class="plbls-field__label" for="qa-d-bucket">Bucket</label><input id="qa-d-bucket" class="plbls-input v-mono" bind:value={form.bucket} autocomplete="off" spellcheck="false" /></div>
        </div>
        <div class="plbls-field plbls-field--large">
          <label class="plbls-field__label" for="qa-d-prefix">Préfixe (facultatif)</label>
          <input id="qa-d-prefix" class="plbls-input v-mono" bind:value={form.prefix} placeholder="quai" autocomplete="off" spellcheck="false" />
        </div>
        <div class="plbls-field plbls-field--large">
          <label class="plbls-field__label" for="qa-d-access">Identifiant d’accès</label>
          <input id="qa-d-access" class="plbls-input v-mono" bind:value={form.access_key_id} autocomplete="off" spellcheck="false" />
        </div>
        <div class="plbls-field plbls-field--large">
          <label class="plbls-field__label" for="qa-d-secret">Secret d’accès</label>
          <input id="qa-d-secret" class="plbls-input v-mono" type="password" bind:value={form.secret_access_key} placeholder={destination.configured ? '•••••••• inchangé si vide' : ''} autocomplete="new-password" spellcheck="false" aria-describedby="qa-d-secret-aide" />
          <span class="plbls-field__aide" id="qa-d-secret-aide">Scellé dans la base de Quai sous la clé maîtresse, jamais réaffiché.</span>
        </div>
        <label class="plbls-checkbox">
          <input class="plbls-checkbox__input" type="checkbox" bind:checked={importer} onchange={() => { if (!importer) form.backup_key = '' }} />
          <span class="plbls-checkbox__case"></span>
          <span class="plbls-checkbox__texte">Importer une clé de backup (reprise sur un nouveau VPS)</span>
        </label>
        {#if importer}
          <div class="plbls-field plbls-field--large">
            <label class="plbls-field__label" for="qa-d-cle">Clé de backup (base64)</label>
            <input id="qa-d-cle" class="plbls-input v-mono" type="password" bind:value={form.backup_key} autocomplete="off" spellcheck="false" aria-describedby="qa-d-cle-aide" />
            <span class="plbls-field__aide" id="qa-d-cle-aide">32 octets en base64, celle de la copie de secours. Elle doit correspondre au dépôt existant.</span>
          </div>
        {/if}
        {#each erreursDestination as m (m)}<p class="v-note qa-rouge">{m}</p>{/each}
        <div class="qa-pied">
          {#if destination.updated_at}<span class="v-note">Modifiée le {dateHeure(destination.updated_at)}</span>{/if}
          <button type="submit" class="plbls-button" disabled={!!busy}>{busy === 'destination' ? 'Test en cours…' : 'Tester et enregistrer'}</button>
        </div>
      </form>

      <section class="qa-carte qa-pile" aria-labelledby="qa-titre-cle">
        <h3 id="qa-titre-cle" class="v-titre qa-petit-titre">Clé de backup</h3>
        {#if !destination.configured}
          <p class="v-note">Créée à la première configuration de la destination (ou importée).</p>
        {:else}
          <p class="v-note">Distincte de la clé maîtresse, elle suffit à relire le dépôt. Gardez-en une copie hors du VPS, à part de la clé maîtresse et de la sauvegarde de quai.db.</p>
          <dl class="qa-def-courte"><dt>Empreinte</dt><dd class="v-mono">{destination.key_fingerprint ?? '—'}</dd></dl>
          {#if cle}
            <div class="qa-cle">
              <code class="v-mono">{cle}</code>
              <div class="qa-pied">
                <button class="plbls-button plbls-button--compact plbls-button--contour" onclick={() => void copierCle()}><Icon name="copie" size={14} /> Copier</button>
                <button class="plbls-button plbls-button--compact plbls-button--discret" onclick={() => (cle = '')}>Masquer</button>
              </div>
            </div>
          {:else}
            <button class="plbls-button plbls-button--contour" disabled={!!busy} onclick={() => void lireCle()}><Icon name="oeil" size={16} /> Afficher la clé pour la copie de secours</button>
          {/if}
        {/if}
      </section>
    </div>

    <section class="qa-bloc" aria-labelledby="qa-titre-reglages-cibles">
      <div class="qa-bloc-tete">
        <h3 id="qa-titre-reglages-cibles" class="v-titre qa-moyen">Cibles</h3>
        <button class="plbls-button plbls-button--contour" onclick={() => ouvrir()}><Icon name="plus" size={16} /> Nouvelle cible</button>
      </div>
      {#if !cibles.length}
        <p class="v-note">Aucune cible.</p>
      {:else}
        <div class="qa-table-cadre">
          <table class="qa-table qa-reglages-table">
            <thead><tr><th scope="col">Cible</th><th scope="col">Contenu</th><th scope="col">Planification</th><th scope="col">Rétention</th><th scope="col"><span class="plbls-sr-only">Actions</span></th></tr></thead>
            <tbody>
              {#each cibles as c (c.id)}
                <tr>
                  <td><strong>{c.name}</strong><div class="qa-petit">{nomGenreCible(c.kind)}{c.enabled ? '' : ' · désactivée'}</div></td>
                  <td class="qa-petit">{contenuCible(c)}</td>
                  <td>{planificationLisible(c.schedule)}{#if c.schedule}<div class="v-mono qa-petit">{c.schedule}</div>{/if}</td>
                  <td class="qa-petit">{retentionLisible(c.retention)}</td>
                  <td class="qa-droite">
                    <div class="qa-boutons">
                      <button class="plbls-button plbls-button--compact plbls-button--contour" onclick={() => ouvrir(c)}>Modifier</button>
                      <button class="plbls-button plbls-button--compact plbls-button--contour plbls-button--danger" disabled={!!busy} onclick={() => void supprimer(c)}>Supprimer</button>
                    </div>
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
    </section>
  {/if}
</div>

{#if edition}
  {@const f = edition}
  <Modal title={f.id === null ? 'Nouvelle cible' : `Modifier ${f.name}`} wide onclose={() => (edition = null)}>
    <form class="qa-pile" onsubmit={(e) => { e.preventDefault(); void enregistrerCible() }}>
      <div class="qa-deux">
        <div class="plbls-field">
          <label class="plbls-field__label" for="qa-c-nom">Nom</label>
          <input id="qa-c-nom" class="plbls-input v-mono" bind:value={f.name} readonly={f.id !== null} autocomplete="off" spellcheck="false" aria-describedby="qa-c-nom-aide" />
          <span class="plbls-field__aide" id="qa-c-nom-aide">{f.id === null ? 'Nom des instantanés dans le dépôt : il ne change plus ensuite.' : 'Le nom ne change pas.'}</span>
        </div>
        <div class="plbls-field">
          <label class="plbls-field__label" for="qa-c-genre">Genre</label>
          <select id="qa-c-genre" class="plbls-select" bind:value={f.kind} disabled={f.id !== null}>
            {#each GENRES as g (g)}<option value={g}>{nomGenreCible(g)}</option>{/each}
          </select>
        </div>
      </div>

      {#if f.kind === 'postgres'}
        <fieldset class="qa-groupe">
          <legend>PostgreSQL</legend>
          <div class="qa-deux">
            <div class="plbls-field"><label class="plbls-field__label" for="qa-c-hote">Hôte</label><input id="qa-c-hote" class="plbls-input v-mono" bind:value={f.host} autocomplete="off" spellcheck="false" /></div>
            <div class="plbls-field"><label class="plbls-field__label" for="qa-c-port">Port</label><input id="qa-c-port" class="plbls-input v-mono" type="number" min="1" max="65535" bind:value={f.port} /></div>
            <div class="plbls-field"><label class="plbls-field__label" for="qa-c-reseau">Réseau Docker</label><input id="qa-c-reseau" class="plbls-input v-mono" bind:value={f.network} autocomplete="off" spellcheck="false" /></div>
            <div class="plbls-field"><label class="plbls-field__label" for="qa-c-image">Image</label><input id="qa-c-image" class="plbls-input v-mono" bind:value={f.image} autocomplete="off" spellcheck="false" /></div>
            <div class="plbls-field"><label class="plbls-field__label" for="qa-c-user">Utilisateur</label><input id="qa-c-user" class="plbls-input v-mono" bind:value={f.user} autocomplete="off" spellcheck="false" /></div>
          </div>
          <div class="qa-deux">
            <div class="plbls-field">
              <label class="plbls-field__label" for="qa-c-portee">Mot de passe : portée du coffre</label>
              <input id="qa-c-portee" class="plbls-input v-mono" list="qa-c-portees" bind:value={f.scope} autocomplete="off" spellcheck="false" />
              <datalist id="qa-c-portees">{#each portees as p (p)}<option value={p}></option>{/each}</datalist>
            </div>
            <div class="plbls-field">
              <label class="plbls-field__label" for="qa-c-cle">Clé dans cette portée</label>
              <input id="qa-c-cle" class="plbls-input v-mono" bind:value={f.key} placeholder="POSTGRES_PASSWORD" autocomplete="off" spellcheck="false" />
            </div>
          </div>
          <p class="v-note">Le mot de passe reste dans le coffre : Quai le lit au lancement et ne le rend jamais.</p>
          <div class="plbls-field plbls-field--large">
            <label class="plbls-field__label" for="qa-c-bases">Bases (vide : toutes les bases hors modèles)</label>
            <input id="qa-c-bases" class="plbls-input v-mono" bind:value={f.databases} placeholder="estompe, aegis" autocomplete="off" spellcheck="false" />
          </div>
        </fieldset>
      {:else if f.kind === 'volumes'}
        <fieldset class="qa-groupe">
          <legend>Volumes Docker</legend>
          {#each f.volumes as v, i (i)}
            <div class="qa-volume">
              <input class="plbls-input v-mono grow" aria-label="Nom du volume {i + 1}" bind:value={v.name} autocomplete="off" spellcheck="false" />
              <label class="plbls-checkbox">
                <input class="plbls-checkbox__input" type="checkbox" bind:checked={v.pause} />
                <span class="plbls-checkbox__case"></span>
                <span class="plbls-checkbox__texte">Pause pendant l’archive</span>
              </label>
              <button type="button" class="qa-retirer" aria-label="Retirer le volume {v.name || i + 1}" disabled={f.volumes.length === 1} onclick={() => (f.volumes = f.volumes.filter((_, j) => j !== i))}><Icon name="x" size={18} /></button>
            </div>
          {/each}
          <button type="button" class="plbls-button plbls-button--compact plbls-button--discret qa-gauche" onclick={() => (f.volumes = [...f.volumes, { name: '', pause: false }])}><Icon name="plus" size={14} /> Ajouter un volume</button>
          <p class="v-note">La pause met en pause les conteneurs gérés par Quai qui montent le volume pendant son archive, puis les reprend.</p>
        </fieldset>
      {:else}
        <p class="v-note">Base SQLite de Quai, copiée sans arrêt. Elle contient le coffre et le secret S3, chiffrés sous la clé maîtresse : la restaurer sans la clé maîtresse ne sert à rien.</p>
      {/if}

      <fieldset class="qa-groupe">
        <legend>Planification et rétention</legend>
        <div class="plbls-field plbls-field--large">
          <label class="plbls-field__label" for="qa-c-cron">Planification (cron à 5 champs, heure locale de l’hôte ; vide : lancement manuel)</label>
          <input id="qa-c-cron" class="plbls-input v-mono" bind:value={f.schedule} placeholder="0 3 * * *" autocomplete="off" spellcheck="false" aria-describedby="qa-c-cron-aide" />
          <span class="plbls-field__aide" id="qa-c-cron-aide">{planificationLisible(f.schedule)}</span>
        </div>
        <div class="qa-quatre">
          <div class="plbls-field"><label class="plbls-field__label" for="qa-c-h">Horaires</label><input id="qa-c-h" class="plbls-input" type="number" min="0" max="1000" bind:value={f.retention.hourly} /></div>
          <div class="plbls-field"><label class="plbls-field__label" for="qa-c-j">Quotidiens</label><input id="qa-c-j" class="plbls-input" type="number" min="0" max="1000" bind:value={f.retention.daily} /></div>
          <div class="plbls-field"><label class="plbls-field__label" for="qa-c-s">Hebdomadaires</label><input id="qa-c-s" class="plbls-input" type="number" min="0" max="1000" bind:value={f.retention.weekly} /></div>
          <div class="plbls-field"><label class="plbls-field__label" for="qa-c-m">Mensuels</label><input id="qa-c-m" class="plbls-input" type="number" min="0" max="1000" bind:value={f.retention.monthly} /></div>
        </div>
        <p class="v-note">Gardés : {retentionLisible(f.retention).toLocaleLowerCase('fr')}. Le plus récent instantané est toujours gardé.</p>
        <label class="plbls-checkbox">
          <input class="plbls-checkbox__input" type="checkbox" bind:checked={f.enabled} />
          <span class="plbls-checkbox__case"></span>
          <span class="plbls-checkbox__texte">Active (sinon, lancement manuel seulement)</span>
        </label>
      </fieldset>

      {#each erreursCible as m (m)}<p class="v-note qa-rouge">{m}</p>{/each}
      <div class="qa-pied">
        <button type="button" class="plbls-button plbls-button--contour" onclick={() => (edition = null)}>Annuler</button>
        <button type="submit" class="plbls-button" disabled={!!busy}>{f.id === null ? 'Créer la cible' : 'Enregistrer'}</button>
      </div>
    </form>
  </Modal>
{/if}

<style>
  .qa-retour { font-size: 14px; color: var(--rose-texte); text-decoration: none; }
  .qa-retour:hover { text-decoration: underline; }
  .qa-tete-texte { display: flex; flex-direction: column; gap: 6px; max-width: 720px; }
  .qa-grand { font-size: clamp(28px, 5vw, 40px); }
  .qa-sous { margin: 0; color: var(--encre-2); font-size: 15px; line-height: 1.5; }
  .qa-reglages-grille { display: flex; flex-wrap: wrap; gap: var(--espace-6); align-items: flex-start; }
  .qa-reglages-grille > form { flex: 999 1 420px; min-width: 0; }
  .qa-reglages-grille > section { flex: 1 1 300px; min-width: 0; }
  .qa-pile { display: flex; flex-direction: column; gap: var(--espace-3); }
  .qa-pile p { margin: 0; }
  .qa-deux { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(200px, 100%), 1fr)); gap: var(--espace-3); }
  .qa-quatre { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(120px, 100%), 1fr)); gap: var(--espace-3); }
  .qa-deux .plbls-field, .qa-quatre .plbls-field { max-width: none; }
  .qa-pied { display: flex; flex-wrap: wrap; gap: var(--espace-2); align-items: center; justify-content: flex-end; }
  .qa-pied .v-note { margin-right: auto; }
  .qa-def-courte { display: grid; grid-template-columns: max-content 1fr; gap: 4px 14px; margin: 0; font-size: 14px; }
  .qa-def-courte dt { color: var(--gris); }
  .qa-def-courte dd { margin: 0; }
  .qa-cle { display: flex; flex-direction: column; gap: var(--espace-2); padding: 14px; border-radius: var(--r); background: var(--dock-fond); color: var(--dock-texte); }
  .qa-cle code { font-size: 13px; overflow-wrap: anywhere; user-select: all; }
  .qa-cle .plbls-button--contour { background: transparent; color: inherit; border-color: color-mix(in srgb, var(--dock-texte) 35%, transparent); }
  .qa-cle .plbls-button--discret { color: inherit; }
  .qa-bloc { display: flex; flex-direction: column; gap: 14px; }
  .qa-bloc-tete { display: flex; flex-wrap: wrap; gap: var(--espace-3); align-items: center; justify-content: space-between; }
  .qa-reglages-table { min-width: 760px; }
  .qa-droite { text-align: right; }
  .qa-boutons { display: inline-flex; flex-wrap: wrap; gap: 6px; justify-content: flex-end; }
  .qa-groupe { margin: 0; padding: 0; border: 0; display: flex; flex-direction: column; gap: var(--espace-3); }
  .qa-groupe legend { margin-bottom: var(--espace-2); padding: 0; font-weight: 600; font-size: 15px; }
  .qa-volume { display: flex; flex-wrap: wrap; gap: var(--espace-3); align-items: center; }
  .qa-volume input.plbls-input { min-width: 180px; }
  .qa-retirer { flex: none; width: 40px; height: 40px; display: grid; place-items: center; border: 0; border-radius: var(--r-s); background: transparent; color: var(--gris); cursor: pointer; }
  .qa-retirer:hover:not(:disabled) { color: var(--danger); }
  .qa-retirer:disabled { opacity: 0.4; cursor: default; }
  .qa-retirer:focus-visible { outline: none; box-shadow: var(--anneau); }
  .qa-gauche { align-self: flex-start; }
</style>
