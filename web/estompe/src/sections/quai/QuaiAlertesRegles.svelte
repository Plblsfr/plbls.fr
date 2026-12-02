<script lang="ts">
  import Icon from '../../components/Icon.svelte'
  import { confirmer } from '../../lib/confirm.svelte'
  import { notify } from '../../lib/ui'
  import { dateHeure, type DroitsQuai } from './quai'
  import {
    alertesApi, canauxDeRegle, changerGenre, conditionRegle, corpsCanal, corpsRegle, delaiLisible, etatCanal, formCanal, formRegle, GENRES_CANAL, genreRegle, genresProposes, LISTE_GENRES_REGLE,
    LISTE_SEVERITES, nomGenreCanal, PERMISSIONS_PUSH, raisonEchec, secretPose, severiteInfo, validerCanal, validerRegle, type Canal, type Canaux, type FormCanal, type FormRegle, type GenreRegle, type Regle,
  } from './alertes'

  let { droits, regles, canaux, services, onregles, oncanaux }: { droits: DroitsQuai; regles: Regle[]; canaux: Canaux | null; services: string[]; onregles: () => Promise<void>; oncanaux: () => Promise<void> } = $props()

  let regleEditee = $state.raw<Regle | null>(null)
  let fRegle = $state<FormRegle | null>(null)
  let canalEdite = $state.raw<Canal | null>(null)
  let fCanal = $state<FormCanal | null>(null)
  let busy = $state(false)

  const liste = $derived(canaux?.channels ?? null)
  const erreursRegle = $derived(fRegle ? validerRegle(fRegle) : [])
  const erreursCanal = $derived(fCanal ? validerCanal(fCanal, canalEdite) : [])
  const genres = $derived(genresProposes(canaux, canalEdite?.kind))
  const tri = $derived(regles.toSorted((a, b) => LISTE_GENRES_REGLE.indexOf(a.kind) - LISTE_GENRES_REGLE.indexOf(b.kind) || a.name.localeCompare(b.name, 'fr')))

  function editerRegle(r: Regle | null) { regleEditee = r; fRegle = formRegle(r) }
  function editerCanal(c: Canal | null) { canalEdite = c; fCanal = formCanal(c, genres[0] ?? 'webhook') }

  async function enregistrerRegle() {
    const f = fRegle
    if (!f || erreursRegle.length) return
    busy = true
    try {
      if (regleEditee) await alertesApi.modifierRegle(regleEditee.id, corpsRegle(f))
      else await alertesApi.creerRegle(corpsRegle(f))
      notify.ok(regleEditee ? 'Règle modifiée.' : 'Règle créée.')
      fRegle = null
      regleEditee = null
      await onregles()
    } catch (e) { notify.error(e, 'La règle n’a pas pu être enregistrée') } finally { busy = false }
  }

  async function basculer(r: Regle) {
    busy = true
    try { await alertesApi.modifierRegle(r.id, { ...corpsRegle(formRegle(r)), enabled: !r.enabled }); notify.ok(r.enabled ? 'Règle désactivée.' : 'Règle activée.'); await onregles() } catch (e) { notify.error(e, 'La règle n’a pas pu être modifiée') } finally { busy = false }
  }

  async function supprimerRegle(r: Regle) {
    if (!(await confirmer({ titre: `Supprimer la règle « ${r.name} » ?`, message: 'Ses alertes en cours sont closes sans notification ; l’historique garde son nom.', action: 'Supprimer', destructif: true }))) return
    busy = true
    try { await alertesApi.supprimerRegle(r.id); notify.ok('Règle supprimée.'); await onregles() } catch (e) { notify.error(e, 'La règle n’a pas pu être supprimée') } finally { busy = false }
  }

  async function enregistrerCanal() {
    const f = fCanal
    if (!f || erreursCanal.length) return
    busy = true
    try {
      if (canalEdite) await alertesApi.modifierCanal(canalEdite.id, corpsCanal(f, canalEdite))
      else await alertesApi.creerCanal(corpsCanal(f))
      notify.ok(canalEdite ? 'Canal modifié.' : 'Canal créé : « Tester » envoie une notification d’essai.')
      fCanal = null
      canalEdite = null
      await oncanaux()
    } catch (e) { notify.error(e, 'Le canal n’a pas pu être enregistré') } finally { busy = false }
  }

  async function tester(c: Canal) {
    busy = true
    try { await alertesApi.testerCanal(c.id); notify.ok(`Notification de test envoyée par « ${c.name} ».`) } catch (e) { notify.fail(raisonEchec(e, 'L’envoi de test a échoué')) } finally { busy = false; await oncanaux() }
  }

  async function supprimerCanal(c: Canal) {
    const n = regles.filter((r) => r.channels.includes(c.id)).length
    if (!(await confirmer({ titre: `Supprimer le canal « ${c.name} » ?`, message: n ? `Il est retiré de ${n} ${n > 1 ? 'règles' : 'règle'}.` : 'Aucune règle ne l’utilise.', action: 'Supprimer', destructif: true }))) return
    busy = true
    try { await alertesApi.supprimerCanal(c.id); notify.ok('Canal supprimé.'); await Promise.all([oncanaux(), onregles()]) } catch (e) { notify.error(e, 'Le canal n’a pas pu être supprimé') } finally { busy = false }
  }

  function cocherCanal(f: FormRegle, id: number, oui: boolean) { f.channels = oui ? [...new Set([...f.channels, id])] : f.channels.filter((x) => x !== id) }
  const aideSecret = (c: Canal | null, f: FormCanal, cle: string) => (secretPose(c, f, cle) ? 'posé, laisser vide pour le garder' : '')
</script>

{#snippet formulaireRegle(f: FormRegle)}
  {@const g = genreRegle(f.kind)}
  <form class="qa-carte qe-form" onsubmit={(e) => { e.preventDefault(); void enregistrerRegle() }}>
    <h3 class="v-titre qa-petit-titre">{regleEditee ? `Modifier « ${regleEditee.name} »` : 'Nouvelle règle'}</h3>
    <div class="qe-champs">
      <label class="plbls-field qe-large"><span class="plbls-field__label">Nom</span><input class="plbls-input" bind:value={f.name} maxlength="100" required /></label>
      <label class="plbls-field"><span class="plbls-field__label">Condition</span>
        <select class="plbls-select" value={f.kind} onchange={(e) => (fRegle = changerGenre(f, e.currentTarget.value as GenreRegle))}>{#each LISTE_GENRES_REGLE as k (k)}<option value={k}>{genreRegle(k).label}</option>{/each}</select>
      </label>
      <label class="plbls-field"><span class="plbls-field__label">Gravité</span><select class="plbls-select" bind:value={f.severity}>{#each LISTE_SEVERITES as s (s)}<option value={s}>{severiteInfo(s).label}</option>{/each}</select></label>
      {#if g.seuil}<label class="plbls-field"><span class="plbls-field__label">Seuil ({g.seuil.unite})</span><input class="plbls-input" type="number" min={g.seuil.min} max={g.seuil.max} step="any" bind:value={f.threshold} /></label>{/if}
      {#if !g.ponctuel}<label class="plbls-field"><span class="plbls-field__label">Délai avant déclenchement (s) · {delaiLisible(f.for_s)}</span><input class="plbls-input" type="number" min="0" max="86400" bind:value={f.for_s} /></label>{/if}
      {#if g.parService}<label class="plbls-field"><span class="plbls-field__label">Service</span><select class="plbls-select" bind:value={f.service}><option value="">tous</option>{#each services as s (s)}<option value={s}>{s}</option>{/each}{#if f.service && !services.includes(f.service)}<option value={f.service}>{f.service}</option>{/if}</select></label>{/if}
    </div>
    <p class="v-note">{g.detail}{g.ponctuel ? ' · évènement ponctuel : sans délai ni retour à la normale' : ''}.</p>
    <fieldset class="qe-canaux">
      <legend class="plbls-field__label">Canaux notifiés</legend>
      {#if !liste?.length}<p class="v-note">Aucun canal : les alertes de cette règle sont gardées sans notification.</p>{/if}
      {#each liste ?? [] as c (c.id)}
        <label class="plbls-checkbox"><input class="plbls-checkbox__input" type="checkbox" checked={f.channels.includes(c.id)} onchange={(e) => cocherCanal(f, c.id, e.currentTarget.checked)} /><span class="plbls-checkbox__case"></span><span class="plbls-checkbox__texte">{c.name} <span class="v-mute">· {nomGenreCanal(c.kind)}{c.enabled ? '' : ', désactivé'}</span></span></label>
      {/each}
    </fieldset>
    <div class="qe-cases">
      {#if !g.ponctuel}<label class="plbls-checkbox"><input class="plbls-checkbox__input" type="checkbox" bind:checked={f.notify_resolved} /><span class="plbls-checkbox__case"></span><span class="plbls-checkbox__texte">Notifier le retour à la normale</span></label>{/if}
      <label class="plbls-checkbox"><input class="plbls-checkbox__input" type="checkbox" bind:checked={f.enabled} /><span class="plbls-checkbox__case"></span><span class="plbls-checkbox__texte">Active</span></label>
    </div>
    {#each erreursRegle as e (e)}<p class="v-note qa-rouge">{e}</p>{/each}
    <div class="qe-actions">
      <button type="submit" class="plbls-button" disabled={busy || !!erreursRegle.length}>{regleEditee ? 'Enregistrer' : 'Créer la règle'}</button>
      <button type="button" class="plbls-button plbls-button--discret" onclick={() => { fRegle = null; regleEditee = null }}>Annuler</button>
    </div>
  </form>
{/snippet}

{#snippet formulaireCanal(f: FormCanal)}
  <form class="qa-carte qe-form" onsubmit={(e) => { e.preventDefault(); void enregistrerCanal() }}>
    <h3 class="v-titre qa-petit-titre">{canalEdite ? `Modifier « ${canalEdite.name} »` : 'Nouveau canal'}</h3>
    <div class="qe-champs">
      <label class="plbls-field"><span class="plbls-field__label">Nom</span><input class="plbls-input" bind:value={f.name} maxlength="100" required /></label>
      <label class="plbls-field"><span class="plbls-field__label">Genre</span><select class="plbls-select" bind:value={f.kind}>{#each genres as g (g)}<option value={g}>{GENRES_CANAL[g].label}</option>{/each}</select></label>
      {#if f.kind === 'webhook' || f.kind === 'discord'}
        <label class="plbls-field qe-large"><span class="plbls-field__label">URL{aideSecret(canalEdite, f, 'url') ? ` (${aideSecret(canalEdite, f, 'url')})` : ''}</span><input class="plbls-input v-mono" type="password" bind:value={f.url} autocomplete="off" spellcheck="false" placeholder={f.kind === 'discord' ? 'https://discord.com/api/webhooks/…' : 'https://'} /></label>
      {/if}
      {#if f.kind === 'webhook'}
        <label class="plbls-field qe-large"><span class="plbls-field__label">Secret de signature, facultatif{aideSecret(canalEdite, f, 'secret') ? ` (${aideSecret(canalEdite, f, 'secret')})` : ''}</span><input class="plbls-input v-mono" type="password" bind:value={f.secret} autocomplete="off" disabled={f.effacerSecret} /></label>
      {/if}
      {#if f.kind === 'ntfy'}
        <label class="plbls-field"><span class="plbls-field__label">Serveur</span><input class="plbls-input v-mono" bind:value={f.server} placeholder="https://ntfy.sh" autocomplete="off" spellcheck="false" /></label>
        <label class="plbls-field"><span class="plbls-field__label">Topic</span><input class="plbls-input v-mono" bind:value={f.topic} autocomplete="off" spellcheck="false" /></label>
        <label class="plbls-field qe-large"><span class="plbls-field__label">Jeton, facultatif{aideSecret(canalEdite, f, 'token') ? ` (${aideSecret(canalEdite, f, 'token')})` : ''}</span><input class="plbls-input v-mono" type="password" bind:value={f.token} autocomplete="off" disabled={f.effacerJeton} /></label>
      {/if}
      {#if f.kind === 'email'}
        <label class="plbls-field qe-large"><span class="plbls-field__label">Destinataires (1 à 10, séparés par des virgules)</span><input class="plbls-input" bind:value={f.to} autocomplete="off" spellcheck="false" /></label>
      {/if}
      {#if f.kind === 'estompe_push'}
        <label class="plbls-field"><span class="plbls-field__label">Comptes ayant</span><select class="plbls-select v-mono" bind:value={f.permission}>{#each PERMISSIONS_PUSH as p (p)}<option value={p}>{p}</option>{/each}</select></label>
      {/if}
    </div>
    <p class="v-note">{GENRES_CANAL[f.kind].detail}.{f.kind === 'email' && canaux && !canaux.smtp_configured ? ' Le SMTP de la plateforme n’est pas configuré (QUAI_SMTP_HOST) : les envois échoueront.' : ''} Les secrets ne sont jamais réaffichés.</p>
    <div class="qe-cases">
      {#if f.kind === 'webhook' && secretPose(canalEdite, f, 'secret')}<label class="plbls-checkbox"><input class="plbls-checkbox__input" type="checkbox" bind:checked={f.effacerSecret} /><span class="plbls-checkbox__case"></span><span class="plbls-checkbox__texte">Retirer le secret de signature</span></label>{/if}
      {#if f.kind === 'ntfy' && secretPose(canalEdite, f, 'token')}<label class="plbls-checkbox"><input class="plbls-checkbox__input" type="checkbox" bind:checked={f.effacerJeton} /><span class="plbls-checkbox__case"></span><span class="plbls-checkbox__texte">Retirer le jeton</span></label>{/if}
      <label class="plbls-checkbox"><input class="plbls-checkbox__input" type="checkbox" bind:checked={f.enabled} /><span class="plbls-checkbox__case"></span><span class="plbls-checkbox__texte">Actif</span></label>
    </div>
    {#each erreursCanal as e (e)}<p class="v-note qa-rouge">{e}</p>{/each}
    <div class="qe-actions">
      <button type="submit" class="plbls-button" disabled={busy || !!erreursCanal.length}>{canalEdite ? 'Enregistrer' : 'Créer le canal'}</button>
      <button type="button" class="plbls-button plbls-button--discret" onclick={() => { fCanal = null; canalEdite = null }}>Annuler</button>
    </div>
  </form>
{/snippet}

<section class="qe-bloc" aria-labelledby="qe-titre-regles">
  <div class="qe-bloc-tete">
    <h3 id="qe-titre-regles" class="v-titre qa-moyen">Règles</h3>
    {#if droits.administrer && !fRegle}<button class="plbls-button plbls-button--contour" disabled={busy} onclick={() => editerRegle(null)}><Icon name="plus" size={16} /> Nouvelle règle</button>{/if}
  </div>
  {#if fRegle}{@render formulaireRegle(fRegle)}{/if}
  {#if !regles.length}
    <div class="qa-carte"><p class="v-note">Aucune règle.</p></div>
  {:else}
    <div class="qa-table-cadre">
      <table class="qa-table qe-table">
        <thead><tr><th scope="col">Règle</th><th scope="col">Condition</th><th scope="col">Gravité</th><th scope="col">Canaux</th><th scope="col">Retour à la normale</th>{#if droits.administrer}<th scope="col"><span class="plbls-sr-only">Actions</span></th>{/if}</tr></thead>
        <tbody>
          {#each tri as r (r.id)}
            {@const sev = severiteInfo(r.severity)}
            <tr class:qe-inactive={!r.enabled}>
              <td><strong>{r.name}</strong>{#if !r.enabled} <span class="v-tag">désactivée</span>{/if}<div class="qa-petit">{genreRegle(r.kind).label}</div></td>
              <td>{conditionRegle(r)}</td>
              <td><span class="v-tag {sev.tone}">{sev.label}</span></td>
              <td>{#if r.channels.length}{canauxDeRegle(r, liste)}{:else}<span class="v-mute">aucun</span>{/if}</td>
              <td>{genreRegle(r.kind).ponctuel ? '—' : r.notify_resolved ? 'notifié' : 'non'}</td>
              {#if droits.administrer}
                <td class="qe-droite">
                  <div class="qe-actions qe-actions--fin">
                    <button class="plbls-button plbls-button--compact plbls-button--contour" disabled={busy} onclick={() => editerRegle(r)}>Modifier</button>
                    <button class="plbls-button plbls-button--compact plbls-button--discret" disabled={busy} onclick={() => void basculer(r)}>{r.enabled ? 'Désactiver' : 'Activer'}</button>
                    <button class="plbls-button plbls-button--compact plbls-button--discret plbls-button--danger" disabled={busy} onclick={() => void supprimerRegle(r)}>Supprimer</button>
                  </div>
                </td>
              {/if}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
</section>

{#if droits.administrer}
  <section class="qe-bloc" aria-labelledby="qe-titre-canaux">
    <div class="qe-bloc-tete">
      <h3 id="qe-titre-canaux" class="v-titre qa-moyen">Canaux</h3>
      {#if canaux && !fCanal}<button class="plbls-button plbls-button--contour" disabled={busy || !genres.length} onclick={() => editerCanal(null)}><Icon name="plus" size={16} /> Nouveau canal</button>{/if}
    </div>
    {#if fCanal}{@render formulaireCanal(fCanal)}{/if}
    {#if !canaux}
      <div class="qa-carte"><p class="v-note">Les canaux n’ont pas pu être lus.</p></div>
    {:else if !canaux.channels.length}
      <div class="qa-carte"><p class="v-note">Aucun canal : les alertes sont gardées, rien n’est envoyé. Un canal se branche ensuite sur les règles voulues.</p></div>
    {:else}
      <div class="qa-table-cadre">
        <table class="qa-table qe-table">
          <thead><tr><th scope="col">Canal</th><th scope="col">Destination</th><th scope="col">État</th><th scope="col"><span class="plbls-sr-only">Actions</span></th></tr></thead>
          <tbody>
            {#each canaux.channels as c (c.id)}
              {@const etat = etatCanal(c)}
              <tr class:qe-inactive={!c.enabled}>
                <td><strong>{c.name}</strong><div class="qa-petit">{nomGenreCanal(c.kind)}{#if !canaux.available_kinds.includes(c.kind)} · non disponible sur ce serveur{/if}</div></td>
                <td class="v-mono qe-cible">{c.target}{#if c.secrets.length}<div class="qa-petit">secrets posés : {c.secrets.join(', ')}</div>{/if}</td>
                <td>
                  <span class="qa-etat"><span class="qa-pastille qa-pastille--{etat.tone}" aria-hidden="true"></span>{etat.label}</span>
                  {#if c.last_error}<div class="qa-petit qa-rouge">{c.last_error}</div>{:else if c.last_sent_at}<div class="qa-petit">dernier envoi {dateHeure(c.last_sent_at)}</div>{/if}
                </td>
                <td class="qe-droite">
                  <div class="qe-actions qe-actions--fin">
                    <button class="plbls-button plbls-button--compact plbls-button--contour" disabled={busy} onclick={() => void tester(c)}>Tester</button>
                    <button class="plbls-button plbls-button--compact plbls-button--discret" disabled={busy} onclick={() => editerCanal(c)}>Modifier</button>
                    <button class="plbls-button plbls-button--compact plbls-button--discret plbls-button--danger" disabled={busy} onclick={() => void supprimerCanal(c)}>Supprimer</button>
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

<style>
  .qe-bloc-tete { display: flex; flex-wrap: wrap; gap: var(--espace-3); align-items: center; justify-content: space-between; }
  .qe-actions--fin { justify-content: flex-end; gap: 6px; }
  .qe-canaux { display: flex; flex-wrap: wrap; gap: var(--espace-2) var(--espace-4); margin: 0; padding: 0; border: 0; }
  .qe-canaux legend { width: 100%; margin-bottom: var(--espace-2); }
  .qe-cases { display: flex; flex-wrap: wrap; gap: var(--espace-4); }
  .qe-inactive td { color: var(--gris); }
  .qe-cible { overflow-wrap: anywhere; font-size: 13px; }
</style>
