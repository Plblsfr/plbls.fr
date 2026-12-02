<script lang="ts">
  import Icon from '../../components/Icon.svelte'
  import Loader from '../../components/Loader.svelte'
  import { confirmer } from '../../lib/confirm.svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import { notify } from '../../lib/ui'
  import QuaiCourbe from './QuaiCourbe.svelte'
  import { dateHeure, quaiApi, type DroitsQuai } from './quai'
  import { barresDisponibilite, certificat, corpsSonde, disponibilite, etatSonde, formSonde, hoteUrl, latence, rafraichirTantQueVisible, resumeSondes, surveillanceApi, toneCertificat, toneDisponibilite, validerSonde, type DetailSonde, type FormSonde, type Sonde } from './surveillance'

  let { id, droits }: { id?: string; droits: DroitsQuai } = $props()

  let sondes = $state.raw<Sonde[] | null>(null)
  let detail = $state.raw<DetailSonde | null>(null)
  let echec = $state(false)
  let services = $state.raw<string[]>([])
  let form = $state<FormSonde | null>(null)
  let busy = $state(false)
  let visibles = $state(20)

  const numero = $derived(id && /^\d+$/.test(id) ? Number(id) : null)
  const creation = $derived(!!id?.startsWith('nouvelle') && droits.administrer)
  const bilan = $derived(sondes ? resumeSondes(sondes) : null)
  const erreurs = $derived(form ? validerSonde(form) : [])

  async function chargerListe() {
    try { sondes = (await surveillanceApi.sondes()).probes; echec = false } catch (e) { if (!sondes) { echec = true; notify.error(e, 'Les sondes n’ont pas pu être lues') } }
  }
  async function chargerDetail(n: number) {
    try { const d = await surveillanceApi.sonde(n); if (numero === n) detail = d; echec = false } catch (e) { if (numero === n && !detail) { echec = true; notify.error(e, 'La sonde n’a pas pu être lue') } }
  }

  $effect(() => {
    const n = numero
    form = null
    detail = null
    if (n === null) { void chargerListe(); return rafraichirTantQueVisible(() => void chargerListe(), 30_000) }
    void chargerDetail(n)
    return rafraichirTantQueVisible(() => void chargerDetail(n), 30_000)
  })
  $effect(() => {
    if (creation) {
      const domaine = id?.split(':')[1]
      const f = formSonde()
      if (domaine) f.url = `https://${domaine}/`
      form = f
    }
  })
  $effect(() => { if (droits.administrer) quaiApi.services().then((r) => (services = r.services.map((s) => s.name).toSorted()), () => {}) })

  async function enregistrer() {
    const f = form
    if (!f || erreurs.length) return
    busy = true
    try {
      if (detail) {
        detail = { ...detail, ...(await surveillanceApi.modifierSonde(detail.id, corpsSonde(f))) }
        form = null
        notify.ok('Sonde modifiée.')
        void chargerDetail(detail.id)
      } else {
        const s = await surveillanceApi.creerSonde(corpsSonde(f))
        notify.ok('Sonde créée : premier contrôle dans quelques secondes.')
        router.go(hrefs.quai('sondes', String(s.id)))
      }
    } catch (e) { notify.error(e, 'La sonde n’a pas pu être enregistrée') } finally { busy = false }
  }

  async function supprimer(s: Sonde) {
    if (!(await confirmer({ titre: `Supprimer la sonde de ${hoteUrl(s.url)} ?`, message: 'La sonde et tout son historique de contrôles sont supprimés.', action: 'Supprimer', destructif: true }))) return
    busy = true
    try { await surveillanceApi.supprimerSonde(s.id); notify.ok('Sonde supprimée.'); router.go(hrefs.quai('sondes')) } catch (e) { notify.error(e, 'La sonde n’a pas pu être supprimée') } finally { busy = false }
  }

  async function depuisRoutes() {
    busy = true
    try {
      const r = await surveillanceApi.sondesDesRoutes()
      notify.ok(r.created.length ? `${r.created.length} ${r.created.length > 1 ? 'sondes créées' : 'sonde créée'}.` : 'Chaque domaine du proxy a déjà sa sonde.')
      await chargerListe()
    } catch (e) { notify.error(e, 'Les sondes n’ont pas pu être créées') } finally { busy = false }
  }

  const fmtMs = (v: number) => latence(v)
</script>

{#snippet formulaire(f: FormSonde)}
  <form class="qa-carte qd-form" onsubmit={(e) => { e.preventDefault(); void enregistrer() }}>
    <h3 class="v-titre qa-petit-titre">{detail ? 'Modifier la sonde' : 'Nouvelle sonde'}</h3>
    <div class="qd-champs">
      <label class="plbls-field qd-large"><span class="plbls-field__label">URL (https, domaine public)</span><input class="plbls-input v-mono" bind:value={f.url} required autocomplete="off" spellcheck="false" /></label>
      <label class="plbls-field"><span class="plbls-field__label">Méthode</span><select class="plbls-select" bind:value={f.method}><option value="GET">GET</option><option value="HEAD">HEAD</option></select></label>
      <label class="plbls-field"><span class="plbls-field__label">Codes attendus</span><input class="plbls-input v-mono" bind:value={f.expected_status} /></label>
      <label class="plbls-field"><span class="plbls-field__label">Intervalle (s)</span><input class="plbls-input" type="number" min="30" max="86400" bind:value={f.interval_s} /></label>
      <label class="plbls-field"><span class="plbls-field__label">Délai (s)</span><input class="plbls-input" type="number" min="1" max="30" step="0.5" bind:value={f.timeout_s} /></label>
      <label class="plbls-field"><span class="plbls-field__label">Échecs avant panne</span><input class="plbls-input" type="number" min="1" max="20" bind:value={f.failures_before_down} /></label>
      <label class="plbls-field"><span class="plbls-field__label">Service rattaché</span><select class="plbls-select" bind:value={f.service}><option value="">aucun</option>{#each services as s (s)}<option value={s}>{s}</option>{/each}</select></label>
      <label class="plbls-field qd-large"><span class="plbls-field__label">Mot-clé attendu dans la page (facultatif, GET)</span><input class="plbls-input" bind:value={f.keyword} disabled={f.method === 'HEAD'} /></label>
    </div>
    <label class="plbls-checkbox"><input class="plbls-checkbox__input" type="checkbox" bind:checked={f.enabled} /><span class="plbls-checkbox__case"></span><span class="plbls-checkbox__texte">Active</span></label>
    {#each erreurs as e (e)}<p class="v-note qa-rouge">{e}</p>{/each}
    <div class="qd-actions">
      <button type="submit" class="plbls-button" disabled={busy || !!erreurs.length}>{detail ? 'Enregistrer' : 'Créer la sonde'}</button>
      <button type="button" class="plbls-button plbls-button--discret" onclick={() => (detail ? (form = null) : router.go(hrefs.quai('sondes')))}>Annuler</button>
    </div>
  </form>
{/snippet}

<div class="film-page qa-page">
  {#if numero !== null || creation}<a class="qd-retour" href={hrefs.quai('sondes')}>← Disponibilité</a>{/if}

  {#if creation && form}
    <h2 class="v-titre qa-grand qd-grand">Nouvelle sonde</h2>
    {@render formulaire(form)}
  {:else if numero !== null}
    {#if !detail}
      {#if echec}<div class="v-empty"><Icon name="alerte" size={28} /><p class="v-note">La sonde n’a pas pu être lue.</p></div>{:else}<Loader />{/if}
    {:else}
      {@const etat = etatSonde(detail)}
      {@const debut = Math.floor(Date.now() / 1000) - 48 * 3600}
      <header class="qd-tete">
        <div class="qd-tete-texte">
          <h2 class="v-titre qd-grand qd-url">{detail.url}</h2>
          <div class="qd-puces">
            <span class="v-tag {etat.tone}">{etat.label}</span>
            {#if detail.service}<a class="qd-puce" href={hrefs.quai('service', detail.service)}>{detail.service}</a>{/if}
            <span class="qd-puce">{detail.method} · {detail.expected_status} · toutes les {detail.interval_s} s</span>
            {#if detail.keyword}<span class="qd-puce">mot-clé « {detail.keyword} »</span>{/if}
          </div>
        </div>
        {#if droits.administrer && !form}
          <div class="qd-actions">
            <button class="plbls-button plbls-button--contour" disabled={busy} onclick={() => (form = formSonde(detail))}>Modifier</button>
            <button class="plbls-button plbls-button--contour plbls-button--danger" disabled={busy} onclick={() => detail && void supprimer(detail)}>Supprimer</button>
          </div>
        {/if}
      </header>
      {#if form}{@render formulaire(form)}{/if}
      <div class="qd-cartes">
        {#each [['24 h', detail.uptime['24h']], ['7 j', detail.uptime['7d']], ['30 j', detail.uptime['30d']]] as [label, v] (label)}
          <div class="qd-carte"><span class="qd-nom">Disponibilité {label}</span><span class="qd-valeur"><span class="qa-pastille qa-pastille--{toneDisponibilite(v as number | null)}" aria-hidden="true"></span>{disponibilite(v as number | null)}</span></div>
        {/each}
        <div class="qd-carte"><span class="qd-nom">Dernier contrôle</span><span class="qd-valeur">{latence(detail.last_duration_ms ?? detail.history[0]?.duration_ms)}</span><span class="qa-petit">{detail.last_check_at ? dateHeure(detail.last_check_at) : 'jamais'}</span></div>
        <div class="qd-carte"><span class="qd-nom">Certificat</span><span class="qd-valeur"><span class="qa-pastille qa-pastille--{toneCertificat(detail.certificate_days_left, detail.certificate_alert_days)}" aria-hidden="true"></span>{certificat(detail.certificate_days_left)}</span><span class="qa-petit">{detail.certificate_expires_at ? `expire le ${dateHeure(detail.certificate_expires_at)}` : 'non lu'}</span></div>
      </div>

      <section class="qa-carte qd-bloc" aria-labelledby="qd-titre-heures">
        <h3 id="qd-titre-heures" class="v-titre qa-petit-titre">Par heure, 7 derniers jours</h3>
        <div class="qd-barres" role="list" aria-label="Disponibilité par heure">
          {#each barresDisponibilite(detail.hourly, 168) as b (b.debut)}
            <span role="listitem" class="qd-barre qd-barre--{b.part === null ? 'vide' : b.tone}" title={b.label} aria-label={b.label}></span>
          {/each}
        </div>
        <div class="qd-axe qa-petit"><span>il y a 7 j</span><span>maintenant</span></div>
      </section>

      <figure class="qa-carte qd-bloc">
        <figcaption><span class="qd-nom">Durée des contrôles, 48 h</span></figcaption>
        <QuaiCourbe titre="Durée des contrôles sur 48 heures, dernier {latence(detail.history[0]?.duration_ms)}" series={[{ id: 'ms', nom: 'Durée', points: detail.history.toReversed().map((h) => ({ t: Math.floor(new Date(h.at).getTime() / 1000), v: h.duration_ms })), couleur: 'var(--rose-fonce)' }]} {debut} fin={debut + 48 * 3600} pas={detail.interval_s} format={fmtMs} />
      </figure>

      <section class="qd-bloc" aria-labelledby="qd-titre-controles">
        <h3 id="qd-titre-controles" class="v-titre qa-petit-titre">Derniers contrôles</h3>
        <div class="qa-table-cadre">
          <table class="qa-table">
            <thead><tr><th scope="col">Quand</th><th scope="col">Résultat</th><th scope="col">Code</th><th scope="col">Durée</th><th scope="col">Erreur</th></tr></thead>
            <tbody>
              {#each detail.history.slice(0, visibles) as h (h.at)}
                <tr><td class="qd-quand">{new Date(h.at).toLocaleString('fr-FR', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' })}</td><td><span class="v-tag {h.ok ? 'ok' : 'dgr'}">{h.ok ? 'OK' : 'Échec'}</span></td><td class="v-mono">{h.status_code ?? '—'}</td><td class="qd-quand">{latence(h.duration_ms)}</td><td class="qa-petit">{h.error ?? ''}</td></tr>
              {:else}
                <tr><td colspan="5" class="v-note">Aucun contrôle sur 48 h.</td></tr>
              {/each}
            </tbody>
          </table>
        </div>
        {#if detail.history.length > visibles}<button class="plbls-button plbls-button--compact plbls-button--discret qd-plus" onclick={() => (visibles += 50)}>Voir plus</button>{/if}
      </section>
    {/if}
  {:else}
    <header class="qd-tete">
      <div class="qd-tete-texte">
        <h2 class="v-titre qa-grand qd-grand">Disponibilité</h2>
        {#if bilan}<p class="qd-sous">{bilan.total ? `${bilan.total} ${bilan.total > 1 ? 'sondes actives' : 'sonde active'}${bilan.enPanne ? ` · ${bilan.enPanne} en panne` : ' · toutes disponibles'} · ${disponibilite(bilan.moyenne)} sur 24 h en moyenne` : 'Aucune sonde active.'}</p>{/if}
      </div>
      {#if droits.administrer}
        <div class="qd-actions">
          <button class="plbls-button plbls-button--contour" disabled={busy} onclick={() => void depuisRoutes()}>Créer depuis les routes</button>
          <a class="plbls-button" href={hrefs.quai('sondes', 'nouvelle')}><Icon name="plus" size={16} /> Nouvelle sonde</a>
        </div>
      {/if}
    </header>
    {#if !sondes}
      {#if echec}<div class="v-empty"><Icon name="alerte" size={28} /><p class="v-note">Les sondes n’ont pas pu être lues.</p><button class="plbls-button plbls-button--compact plbls-button--contour" onclick={() => void chargerListe()}>Réessayer</button></div>{:else}<Loader />{/if}
    {:else if !sondes.length}
      <div class="qa-carte"><p class="v-note">Aucune sonde. {droits.administrer ? '« Créer depuis les routes » ajoute une sonde https://<domaine>/ pour chaque domaine du proxy.' : ''}</p></div>
    {:else}
      <div class="qa-table-cadre">
        <table class="qa-table qd-table">
          <thead><tr><th scope="col">URL</th><th scope="col">Service</th><th scope="col">État</th><th scope="col">24 h</th><th scope="col">7 j</th><th scope="col">30 j</th><th scope="col">Latence</th><th scope="col">Certificat</th></tr></thead>
          <tbody>
            {#each sondes as s (s.id)}
              {@const e = etatSonde(s)}
              <tr>
                <td><a class="qd-lien v-mono" href={hrefs.quai('sondes', String(s.id))}>{s.url.replace(/^https:\/\//, '')}</a>{#if s.last_check_at}<div class="qa-petit">vérifiée {dateHeure(s.last_check_at)}</div>{/if}</td>
                <td>{#if s.service}<a href={hrefs.quai('service', s.service)}>{s.service}</a>{:else}<span class="v-mute">—</span>{/if}</td>
                <td><span class="qa-etat"><span class="qa-pastille qa-pastille--{e.tone}" aria-hidden="true"></span>{e.label}</span></td>
                {#each [s.uptime['24h'], s.uptime['7d'], s.uptime['30d']] as v, i (i)}<td class="qd-nombre qd-dispo--{toneDisponibilite(v)}">{disponibilite(v)}</td>{/each}
                <td class="qd-nombre">{latence(s.last_duration_ms)}</td>
                <td><span class="v-tag {toneCertificat(s.certificate_days_left)}">{certificat(s.certificate_days_left)}</span></td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  {/if}
</div>

<style>
  .qd-retour { font-size: 14px; color: var(--rose-texte); text-decoration: none; }
  .qd-retour:hover { text-decoration: underline; }
  .qd-tete { display: flex; flex-wrap: wrap; gap: var(--espace-4); align-items: flex-end; justify-content: space-between; }
  .qd-tete-texte { display: flex; flex-direction: column; gap: var(--espace-2); min-width: 0; }
  .qd-grand { font-size: clamp(26px, 5vw, 40px); margin: 0; }
  .qd-url { font-size: clamp(20px, 4vw, 32px); overflow-wrap: anywhere; font-family: var(--f-mono); font-weight: 500; }
  .qd-sous { margin: 0; color: var(--encre-2); font-size: 16px; }
  .qd-puces { display: flex; flex-wrap: wrap; gap: var(--espace-2); align-items: center; font-size: 13px; }
  .qd-puce { padding: 4px 10px; border-radius: var(--r-p); background: var(--papier-2); color: var(--encre-2); text-decoration: none; overflow-wrap: anywhere; }
  a.qd-puce:hover { text-decoration: underline; }
  .qd-actions { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; }
  .qd-cartes { display: grid; grid-template-columns: repeat(auto-fit, minmax(160px, 1fr)); gap: var(--espace-4); }
  .qd-carte { display: flex; flex-direction: column; gap: 6px; padding: 18px 20px; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); }
  .qd-nom { font-size: 13px; color: var(--gris); }
  .qd-valeur { display: flex; gap: 8px; align-items: center; font-family: var(--f-titre); font-size: 26px; font-weight: 700; font-variant-numeric: tabular-nums; }
  .qd-bloc { display: flex; flex-direction: column; gap: 12px; margin: 0; min-width: 0; }
  .qd-barres { display: grid; grid-template-columns: repeat(168, 1fr); gap: 1px; height: 36px; }
  .qd-barre { border-radius: 2px; background: var(--ok); }
  .qd-barre--att { background: var(--attention); }
  .qd-barre--dgr { background: var(--danger); }
  .qd-barre--vide { background: var(--papier-3); }
  .qd-axe { display: flex; justify-content: space-between; }
  .qd-table { min-width: 860px; }
  .qd-lien { color: var(--encre); font-weight: 600; text-decoration: none; overflow-wrap: anywhere; }
  .qd-lien:hover { text-decoration: underline; }
  .qd-nombre { font-variant-numeric: tabular-nums; white-space: nowrap; }
  .qd-dispo--att { color: var(--attention); font-weight: 600; }
  .qd-dispo--dgr { color: var(--danger); font-weight: 600; }
  .qd-plus { align-self: center; }
  .qd-form { display: flex; flex-direction: column; gap: var(--espace-3); }
  .qd-form p { margin: 0; }
  .qd-champs { display: flex; flex-wrap: wrap; gap: var(--espace-3); }
  .qd-champs .plbls-field { flex: 1 1 160px; max-width: none; }
  .qd-champs .qd-large { flex: 2 1 320px; }
  .qd-champs input, .qd-champs select { width: 100%; box-sizing: border-box; }
  .qd-quand { white-space: nowrap; }
</style>
