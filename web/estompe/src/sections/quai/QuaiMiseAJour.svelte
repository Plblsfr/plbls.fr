<script lang="ts">
  import Icon from '../../components/Icon.svelte'
  import Loader from '../../components/Loader.svelte'
  import { confirmer } from '../../lib/confirm.svelte'
  import { notify } from '../../lib/ui'
  import { dateHeure, etapeMaj, etatMaj, majEnCours, proxyMaj, quaiApi, type DroitsQuai, type MiseAJour, type PublicationQuai } from './quai'

  let { droits }: { droits: DroitsQuai } = $props()

  let maj = $state.raw<MiseAJour | null>(null)
  let failed = $state(false)
  let injoignable = $state(false)
  let busy = $state('')

  const enCours = $derived(majEnCours(maj) || busy === 'lancement')

  async function load() {
    try {
      maj = await quaiApi.miseAJour()
      failed = false
      injoignable = false
    } catch (e) {
      if (maj && enCours) injoignable = true
      else { failed = true; if (!maj) notify.error(e, 'L’état des mises à jour est indisponible') }
    }
  }
  $effect(() => { void load() })
  $effect(() => {
    if (!enCours) return
    const t = setInterval(() => void load(), 2000)
    return () => clearInterval(t)
  })

  async function verifier() {
    busy = 'verification'
    try {
      maj = await quaiApi.verifierMiseAJour()
      if (maj.check_error) notify.fail(`La vérification a échoué : ${maj.check_error}`)
      else notify.ok(maj.latest ? `Version ${maj.latest.version} disponible.` : 'Quai est à jour.')
    } catch (e) { notify.error(e, 'La vérification a échoué') } finally { busy = '' }
  }

  async function lancer(p: PublicationQuai) {
    if (!maj) return
    if (!(await confirmer({ titre: `Mettre Quai à jour en ${p.version} ?`, message: `Quai télécharge et vérifie la version ${p.version}, copie son état puis redémarre : l’interface est indisponible quelques secondes. Si la nouvelle version ne démarre pas, la ${maj.current} est rétablie automatiquement. Les conteneurs des services ne sont pas redémarrés.`, action: 'Mettre à jour' }))) return
    busy = 'lancement'
    try {
      await quaiApi.mettreAJour(p.version)
      notify.ok(`Mise à jour vers ${p.version} lancée.`)
      await load()
    } catch (e) { notify.error(e, 'La mise à jour n’a pas pu être lancée') } finally { busy = '' }
  }
</script>

<div class="film-page qa-page">
  <div class="film-filters">
    <h2 class="v-titre film-filters-title">Mise à jour de Quai</h2>
    <button class="plbls-button plbls-button--compact plbls-button--contour" disabled={!!busy} onclick={() => void load()}><Icon name="actualise" size={14} /> Actualiser</button>
  </div>
  {#if !maj}
    {#if failed}<div class="v-empty"><Icon name="alerte" size={28} /><p class="v-note">L’état des mises à jour n’a pas pu être lu.</p></div>{:else}<Loader />{/if}
  {:else}
    <section class="qa-carte qa-pile" aria-labelledby="qa-titre-version">
      <h3 id="qa-titre-version" class="v-titre qa-petit-titre">Version installée</h3>
      <dl class="qa-def">
        <dt>Version</dt><dd class="v-mono">{maj.current}</dd>
        <dt>Plateforme</dt><dd class="v-mono">{maj.target}</dd>
        <dt>Vérifié</dt><dd>{maj.checked_at ? dateHeure(maj.checked_at) : 'jamais'}</dd>
      </dl>
      {#if !maj.enabled && maj.disabled_reason}<p class="v-note qa-rouge">Mise à jour désactivée : {maj.disabled_reason}</p>{/if}
      {#if maj.check_error}<p class="v-note qa-rouge">Dernière vérification : {maj.check_error}</p>{/if}
      {#if droits.administrer && maj.enabled}
        <div class="qa-boutons">
          <button class="plbls-button plbls-button--contour" disabled={!!busy || enCours} onclick={() => void verifier()}>Vérifier maintenant</button>
        </div>
      {/if}
    </section>

    {#if enCours}
      <section class="qa-carte qa-pile" aria-live="polite">
        <h3 class="v-titre qa-petit-titre">Mise à jour en cours</h3>
        {#if maj.in_progress}
          <p>Vers <span class="v-mono">{maj.in_progress.to}</span> : {etapeMaj(maj.in_progress.step)}…</p>
        {:else}
          <p>Redémarrage de Quai et contrôle de la nouvelle version…</p>
        {/if}
        {#if injoignable}<p class="v-note">Quai ne répond pas pendant son redémarrage, nouvelle tentative toutes les deux secondes.</p>{/if}
      </section>
    {/if}

    <section class="qa-pile" aria-labelledby="qa-titre-dispo">
      <h3 id="qa-titre-dispo" class="v-titre qa-moyen">Versions disponibles</h3>
      {#if !maj.releases.length}
        <p class="v-note">{maj.checked_at ? 'Quai est à jour.' : 'Aucune vérification pour l’instant.'}</p>
      {:else}
        {#each maj.releases as p, i (p.tag)}
          <article class="qa-carte qa-pile">
            <div class="qa-boutons qa-entete-maj">
              <strong class="v-mono">{p.version}</strong>
              {#if i === 0}<span class="v-note">la plus récente</span>{/if}
              {#if p.published_at}<span class="v-note">publiée le {dateHeure(p.published_at)}</span>{/if}
              {#if p.url}<a href={p.url} target="_blank" rel="noopener noreferrer">Notes sur GitHub</a>{/if}
            </div>
            {#if p.notes.trim()}<pre class="qa-notes-maj">{p.notes.trim()}</pre>{/if}
            {#if droits.administrer && maj.enabled}
              <div class="qa-boutons">
                <button class="plbls-button" class:plbls-button--contour={i > 0} disabled={!!busy || enCours} onclick={() => void lancer(p)}>Mettre à jour en {p.version}</button>
              </div>
            {/if}
          </article>
        {/each}
      {/if}
    </section>

    {#if maj.history.length}
      <section class="qa-pile" aria-labelledby="qa-titre-historique">
        <h3 id="qa-titre-historique" class="v-titre qa-moyen">Historique</h3>
        <div class="qa-table-cadre">
          <table class="qa-table">
            <thead><tr><th scope="col">Date</th><th scope="col">Versions</th><th scope="col">Par</th><th scope="col">Résultat</th><th scope="col">Proxy</th></tr></thead>
            <tbody>
              {#each maj.history as l (l.id)}
                <tr>
                  <td class="qa-nowrap">{dateHeure(l.started_at)}</td>
                  <td class="v-mono qa-nowrap">{l.from} → {l.to}</td>
                  <td>{l.name}</td>
                  <td>
                    <span class:qa-rouge={l.state === 'echec' || l.state === 'annulee'}>{etatMaj(l.state)}</span>{#if l.state === 'en_cours' && l.step} · {etapeMaj(l.step)}{/if}
                    {#if l.message}<div class="v-note qa-petit">{l.message}</div>{/if}
                    {#if l.state_copy}<div class="v-note qa-petit">Copie de l’état : <span class="v-mono">{l.state_copy}</span></div>{/if}
                  </td>
                  <td>{proxyMaj(l.proxy) || '—'}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      </section>
    {/if}
  {/if}
</div>

<style>
  .qa-entete-maj { align-items: baseline; }
  .qa-notes-maj { white-space: pre-wrap; overflow-wrap: anywhere; margin: 0; font: inherit; max-height: 16rem; overflow: auto; }
</style>
