<script lang="ts">
  import Icon from '../../components/Icon.svelte'
  import Loader from '../../components/Loader.svelte'
  import { confirmer } from '../../lib/confirm.svelte'
  import { hrefs } from '../../lib/route.svelte'
  import { notify } from '../../lib/ui'
  import QuaiAlertesRegles from './QuaiAlertesRegles.svelte'
  import { dateHeure, duree, quaiApi, type DroitsQuai } from './quai'
  import { rafraichirTantQueVisible } from './surveillance'
  import {
    alertesApi, alertesEnCours, attentes, bandeauMiseAJour, corpsSilence, DUREES_SILENCE, etatAlerte, etatMiseAJour, formSilence, genreRegle, historique, lienSujet, nomSujet, peutAccuser,
    porteeSilence, resteAvant, resumeAlertes, severiteInfo, silenceDeAlerte, silencesActifs, validerSilence, valeurAlerte, type Alerte, type Canaux, type FormSilence, type ListeAlertes, type MiseAJour,
    type Regle, type Silence,
  } from './alertes'

  let { droits }: { droits: DroitsQuai } = $props()

  let liste = $state.raw<ListeAlertes | null>(null)
  let regles = $state.raw<Regle[]>([])
  let canaux = $state.raw<Canaux | null>(null)
  let silences = $state.raw<Silence[]>([])
  let maj = $state.raw<MiseAJour | null>(null)
  let services = $state.raw<string[]>([])
  let echec = $state(false)
  let busy = $state(false)
  let limite = $state(200)
  let visibles = $state(30)
  let form = $state<FormSilence | null>(null)
  let maintenant = $state(new Date())

  const actifs = $derived(silencesActifs(silences, maintenant))
  const enCours = $derived(liste ? alertesEnCours(liste.alerts) : [])
  const passees = $derived(liste ? historique(liste.alerts) : [])
  const resume = $derived(resumeAlertes(liste, actifs.length))
  const attente = $derived(liste ? attentes(liste.pending, regles, maintenant) : [])
  const bandeau = $derived(bandeauMiseAJour(maj))
  const erreurs = $derived(form ? validerSilence(form) : [])

  async function chargerAlertes() {
    try { liste = await alertesApi.alertes('all', limite); echec = false } catch (e) { if (!liste) { echec = true; notify.error(e, 'Les alertes n’ont pas pu être lues') } }
    maintenant = new Date()
  }
  async function chargerRegles() { try { regles = (await alertesApi.regles()).rules } catch { regles = [] } }
  async function chargerCanaux() { if (droits.administrer) try { canaux = await alertesApi.canaux() } catch { canaux = null } }
  async function chargerSilences() { try { silences = (await alertesApi.silences()).silences } catch { silences = [] } }
  async function charger() {
    await Promise.all([chargerAlertes(), chargerRegles(), chargerCanaux(), chargerSilences(), alertesApi.miseAJour().then((u) => (maj = u), () => (maj = null))])
  }

  $effect(() => { void charger(); return rafraichirTantQueVisible(() => void Promise.all([chargerAlertes(), chargerSilences()]), 30_000) })
  $effect(() => { if (droits.piloter || droits.administrer) quaiApi.services().then((r) => (services = r.services.map((s) => s.name).toSorted()), () => {}) })

  async function accuser(a: Alerte) {
    busy = true
    try { await alertesApi.accuser(a.id); notify.ok('Alerte accusée.'); await chargerAlertes() } catch (e) { notify.error(e, 'L’accusé de réception a échoué') } finally { busy = false }
  }

  async function silenceRapide(a: Alerte, duree_s: number) {
    busy = true
    try {
      await alertesApi.creerSilence(silenceDeAlerte(a, duree_s))
      notify.ok(`${porteeSilence(a, regles)} en silence pendant ${DUREES_SILENCE.find((d) => d.s === duree_s)?.label ?? `${duree_s} s`}.`)
      await Promise.all([chargerSilences(), chargerAlertes()])
    } catch (e) { notify.error(e, 'La mise en silence a échoué') } finally { busy = false }
  }

  async function creerSilence() {
    const f = form
    if (!f || erreurs.length) return
    busy = true
    try { await alertesApi.creerSilence(corpsSilence(f)); form = null; notify.ok('Silence posé.'); await chargerSilences() } catch (e) { notify.error(e, 'La mise en silence a échoué') } finally { busy = false }
  }

  async function lever(s: Silence) {
    if (!(await confirmer({ titre: 'Lever ce silence ?', message: `${porteeSilence(s, regles)} : les alertes qui se déclenchent ensuite seront de nouveau notifiées.`, action: 'Lever' }))) return
    busy = true
    try { await alertesApi.leverSilence(s.id); notify.ok('Silence levé.'); await chargerSilences() } catch (e) { notify.error(e, 'Le silence n’a pas pu être levé') } finally { busy = false }
  }

  async function verifier() {
    busy = true
    try { maj = await alertesApi.verifierMiseAJour(); notify.ok(maj.error ? 'Vérification faite, avec une erreur.' : maj.available ? `Quai ${maj.latest} est disponible.` : 'Quai est à jour.') } catch (e) { notify.error(e, 'La vérification a échoué') } finally { busy = false }
  }

  function plus() {
    visibles += 50
    if (visibles > passees.length && limite < 500) { limite = 500; void chargerAlertes() }
  }

  const quand = (iso: string) => new Date(iso).toLocaleString('fr-FR', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' })
</script>

{#snippet sujet(a: Alerte)}
  {@const l = lienSujet(a.subject)}
  {#if l}<a href={hrefs.quai(l.section, l.id)}>{nomSujet(a.subject)}</a>{:else}{nomSujet(a.subject)}{/if}
{/snippet}

<div class="film-page qa-page">
  <header class="qe-tete">
    <div class="qe-tete-texte">
      <h2 class="v-titre qa-grand qe-grand">Alertes</h2>
      {#if liste}<p class="qe-sous"><span class="qa-etat"><span class="qa-pastille qa-pastille--{resume.tone}" aria-hidden="true"></span>{resume.titre}</span>{resume.detail ? ` · ${resume.detail}` : ''}</p>{/if}
    </div>
    <div class="qe-actions">
      {#if droits.piloter && !form}<button class="plbls-button plbls-button--contour" disabled={busy} onclick={() => (form = formSilence())}><Icon name="cloche" size={16} /> Mettre en silence</button>{/if}
      <button class="plbls-button plbls-button--contour" disabled={busy} onclick={() => void charger()}><Icon name="actualise" size={16} /> Actualiser</button>
    </div>
  </header>

  {#if bandeau}
    <div class="qe-bandeau" role="status">
      <Icon name="telecharge" size={20} />
      <div class="grow"><strong>{bandeau.titre}</strong> · {bandeau.detail}. La mise à jour se fait sur l’hôte (binaire et unité systemd).</div>
      {#if bandeau.url}<a href={bandeau.url} target="_blank" rel="noopener noreferrer">Voir la release</a>{/if}
    </div>
  {/if}

  {#if form}
    <form class="qa-carte qe-form" onsubmit={(e) => { e.preventDefault(); void creerSilence() }}>
      <h3 class="v-titre qa-petit-titre">Mettre en silence</h3>
      <p class="v-note">Les alertes qui se déclenchent pendant un silence sont gardées sans être notifiées, ni leur retour à la normale.</p>
      <div class="qe-champs">
        <label class="plbls-field"><span class="plbls-field__label">Portée</span>
          <select class="plbls-select" bind:value={form.portee}>
            <option value="global">Toutes les alertes</option><option value="rule">Une règle</option><option value="service">Un service</option><option value="rule_service">Une règle pour un service</option>
          </select>
        </label>
        {#if form.portee === 'rule' || form.portee === 'rule_service'}
          <label class="plbls-field"><span class="plbls-field__label">Règle</span><select class="plbls-select" bind:value={form.rule_id}><option value={null}>choisir…</option>{#each regles as r (r.id)}<option value={r.id}>{r.name}</option>{/each}</select></label>
        {/if}
        {#if form.portee === 'service' || form.portee === 'rule_service'}
          <label class="plbls-field"><span class="plbls-field__label">Service</span><select class="plbls-select" bind:value={form.service}><option value="">choisir…</option>{#each services as s (s)}<option value={s}>{s}</option>{/each}</select></label>
        {/if}
        <label class="plbls-field"><span class="plbls-field__label">Durée</span><select class="plbls-select" bind:value={form.duration_s}>{#each DUREES_SILENCE as d (d.s)}<option value={d.s}>{d.label}</option>{/each}</select></label>
        <label class="plbls-field qe-large"><span class="plbls-field__label">Raison (facultative)</span><input class="plbls-input" bind:value={form.reason} maxlength="200" /></label>
      </div>
      {#each erreurs as e (e)}<p class="v-note qa-rouge">{e}</p>{/each}
      <div class="qe-actions">
        <button type="submit" class="plbls-button" disabled={busy || !!erreurs.length}>Mettre en silence</button>
        <button type="button" class="plbls-button plbls-button--discret" onclick={() => (form = null)}>Annuler</button>
      </div>
    </form>
  {/if}

  {#if !liste}
    {#if echec}<div class="v-empty"><Icon name="alerte" size={28} /><p class="v-note">Les alertes n’ont pas pu être lues.</p><button class="plbls-button plbls-button--compact plbls-button--contour" onclick={() => void charger()}>Réessayer</button></div>{:else}<Loader />{/if}
  {:else}
    <section class="qe-bloc" aria-labelledby="qe-titre-cours">
      <h3 id="qe-titre-cours" class="v-titre qa-moyen">En cours</h3>
      {#if !enCours.length}
        <div class="qa-carte"><p class="v-note">Aucune alerte en cours.</p></div>
      {:else}
        <div class="qa-table-cadre">
          <table class="qa-table qe-table">
            <thead><tr><th scope="col">Gravité</th><th scope="col">Alerte</th><th scope="col">Depuis</th><th scope="col">État</th>{#if droits.piloter}<th scope="col"><span class="plbls-sr-only">Actions</span></th>{/if}</tr></thead>
            <tbody>
              {#each enCours as a (a.id)}
                {@const sev = severiteInfo(a.severity)}
                {@const etat = etatAlerte(a)}
                <tr>
                  <td><span class="v-tag {sev.tone}">{sev.label}</span></td>
                  <td>
                    <strong>{a.rule_name}</strong> · {@render sujet(a)}
                    <div class="qa-petit">{a.message}{valeurAlerte(a) ? ` · ${valeurAlerte(a)}` : ''}{a.occurrences > 1 ? ` · ${a.occurrences} occurrences` : ''}</div>
                    {#if a.acknowledged_at}<div class="qa-petit">accusée par {a.acknowledged_by ?? '?'} le {dateHeure(a.acknowledged_at)}</div>{/if}
                  </td>
                  <td class="qe-quand">{quand(a.started_at)}<div class="qa-petit">{duree(a.started_at, null, maintenant)}</div></td>
                  <td><span class="qa-etat"><span class="qa-pastille qa-pastille--{etat.tone}" aria-hidden="true"></span>{etat.label}</span></td>
                  {#if droits.piloter}
                    <td class="qe-droite">
                      <div class="qe-actions qe-actions--ligne">
                        {#if peutAccuser(a)}<button class="plbls-button plbls-button--compact plbls-button--contour" disabled={busy} onclick={() => void accuser(a)}>Accuser</button>{/if}
                        {#if a.rule_id !== null && !a.silenced}
                          <select class="plbls-select qe-silence" aria-label="Mettre en silence {a.rule_name}{a.service ? ` pour ${a.service}` : ''}" disabled={busy} value="" onchange={(e) => { const v = Number(e.currentTarget.value); e.currentTarget.value = ''; if (v) void silenceRapide(a, v) }}>
                            <option value="">Silence…</option>
                            {#each DUREES_SILENCE as d (d.s)}<option value={d.s}>{d.label}</option>{/each}
                          </select>
                        {/if}
                      </div>
                    </td>
                  {/if}
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
      {#if attente.length}
        <div class="qa-carte qe-attente">
          <span class="qe-nom">En attente du délai</span>
          <ul>{#each attente as p (p.cle)}<li><strong>{p.regle}</strong> · {p.sujet} · vraie depuis {p.depuis}, {p.reste}</li>{/each}</ul>
        </div>
      {/if}
    </section>

    {#if actifs.length}
      <section class="qe-bloc" aria-labelledby="qe-titre-silences">
        <h3 id="qe-titre-silences" class="v-titre qa-moyen">Silences en cours</h3>
        <div class="qa-table-cadre">
          <table class="qa-table">
            <thead><tr><th scope="col">Portée</th><th scope="col">Jusqu’à</th><th scope="col">Posé par</th>{#if droits.piloter}<th scope="col"><span class="plbls-sr-only">Actions</span></th>{/if}</tr></thead>
            <tbody>
              {#each actifs as s (s.id)}
                <tr>
                  <td>{porteeSilence(s, regles)}{#if s.reason}<div class="qa-petit">{s.reason}</div>{/if}</td>
                  <td class="qe-quand">{quand(s.until)}<div class="qa-petit">{resteAvant(s.until, maintenant)}</div></td>
                  <td>{s.created_by}<div class="qa-petit">{quand(s.created_at)}</div></td>
                  {#if droits.piloter}<td class="qe-droite"><button class="plbls-button plbls-button--compact plbls-button--contour" disabled={busy} onclick={() => void lever(s)}>Lever</button></td>{/if}
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      </section>
    {/if}

    <QuaiAlertesRegles {droits} {regles} {canaux} {services} onregles={chargerRegles} oncanaux={chargerCanaux} />

    {#if maj}
      <p class="qe-maj v-note">
        <span>{etatMiseAJour(maj)}</span>
        {#if droits.piloter && maj.enabled}<button class="plbls-button plbls-button--compact plbls-button--discret" disabled={busy} onclick={() => void verifier()}>Vérifier maintenant</button>{/if}
      </p>
    {/if}

    <section class="qe-bloc" aria-labelledby="qe-titre-historique">
      <h3 id="qe-titre-historique" class="v-titre qa-moyen">Historique</h3>
      {#if !passees.length}
        <div class="qa-carte"><p class="v-note">Aucune alerte résolue.</p></div>
      {:else}
        <div class="qa-table-cadre">
          <table class="qa-table qe-table">
            <thead><tr><th scope="col">Gravité</th><th scope="col">Alerte</th><th scope="col">Début</th><th scope="col">Durée</th><th scope="col">Notifiée</th></tr></thead>
            <tbody>
              {#each passees.slice(0, visibles) as a (a.id)}
                {@const sev = severiteInfo(a.severity)}
                <tr>
                  <td><span class="v-tag {sev.tone}">{sev.label}</span></td>
                  <td><strong>{a.rule_name}</strong> · {@render sujet(a)}<div class="qa-petit">{a.message}{a.occurrences > 1 ? ` · ${a.occurrences} occurrences` : ''}{a.acknowledged_by ? ` · accusée par ${a.acknowledged_by}` : ''}</div></td>
                  <td class="qe-quand">{quand(a.started_at)}</td>
                  <td class="qe-quand">{genreRegle(a.kind).ponctuel && !a.acknowledged_at ? '—' : duree(a.started_at, a.resolved_at)}</td>
                  <td>{a.silenced ? 'non (silence)' : 'oui'}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        {#if passees.length > visibles || (limite < 500 && liste.alerts.length >= limite)}<button class="plbls-button plbls-button--compact plbls-button--discret qe-plus" onclick={plus}>Voir plus</button>{/if}
      {/if}
    </section>
  {/if}
</div>

<style>
  .qe-tete { display: flex; flex-wrap: wrap; gap: var(--espace-4); align-items: flex-end; justify-content: space-between; }
  .qe-tete-texte { display: flex; flex-direction: column; gap: var(--espace-2); min-width: 0; }
  .qe-grand { font-size: clamp(26px, 5vw, 40px); margin: 0; }
  .qe-sous { margin: 0; color: var(--encre-2); font-size: 16px; }
  :global(.qe-actions) { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; }
  .qe-actions--ligne { justify-content: flex-end; gap: 8px; }
  .qe-bandeau { display: flex; flex-wrap: wrap; gap: var(--espace-3); align-items: center; padding: 14px 18px; border-radius: var(--r-l); background: var(--info-fond); color: var(--info); }
  .qe-bandeau strong, .qe-bandeau a { color: inherit; }
  .qe-bandeau a { font-weight: 600; }
  :global(.qe-bloc) { display: flex; flex-direction: column; gap: 12px; min-width: 0; }
  :global(.qe-form) { display: flex; flex-direction: column; gap: var(--espace-3); }
  :global(.qe-form p) { margin: 0; }
  :global(.qe-champs) { display: flex; flex-wrap: wrap; gap: var(--espace-3); align-items: flex-end; }
  :global(.qe-champs .plbls-field) { flex: 1 1 160px; max-width: none; }
  :global(.qe-champs .qe-large) { flex: 2 1 320px; }
  :global(.qe-champs input:not([type='checkbox'])), :global(.qe-champs select) { width: 100%; box-sizing: border-box; }
  :global(.qe-table) { min-width: 760px; }
  :global(.qe-quand) { white-space: nowrap; }
  :global(.qe-droite) { text-align: right; }
  .qe-silence { width: auto; min-width: 110px; }
  .qe-attente { display: flex; flex-direction: column; gap: 6px; font-size: 14px; }
  .qe-nom { font-size: 13px; color: var(--gris); }
  .qe-attente ul { margin: 0; padding-left: 18px; }
  .qe-maj { display: flex; flex-wrap: wrap; gap: var(--espace-2); align-items: center; margin: 0; }
  .qe-plus { align-self: center; }
</style>
