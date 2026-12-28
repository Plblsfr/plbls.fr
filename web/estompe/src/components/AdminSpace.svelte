<script lang="ts">
  import { Icon, confirmer, Progression, Etiquette, Attente, pluriel } from '@plbls/ui-svelte'
  import BadgeAdmin from '../blocks/badges/BadgeAdmin.svelte'
  import AdminReports from '../blocks/signalements/AdminReports.svelte'
  import NouveautesAdmin from './nouveautes/NouveautesAdmin.svelte'
  import LimitesAdmin from './limites/LimitesAdmin.svelte'
  import EvenementsAdmin from './evenements/EvenementsAdmin.svelte'
  import ATraiter from './ATraiter.svelte'
  import EcrireAuxGens from './EcrireAuxGens.svelte'
  import Entete from './Entete.svelte'
  import ServerIcon from './ServerIcon.svelte'
  import { api } from '../lib/api'
  import { adresseMisesAJour } from '../lib/config'
  import { adminSection, titreSection } from '../lib/admin'
  import { aTraiter } from '../lib/atraiter.svelte'
  import { app } from '../lib/store.svelte'
  import EspaceDiffere from './EspaceDiffere.svelte'
  import AccesAdmin from './acces/AccesAdmin.svelte'
  import VigieAdmin from '../sections/vigie/VigieAdmin.svelte'
  import GrenierAdmin from '../sections/grenier/GrenierAdmin.svelte'
  import SentinelleAdmin from '../sections/sentinelle/SentinelleAdmin.svelte'
  import { hrefs, router } from '../lib/route.svelte'
  import { Lecture } from '../lib/lecture.svelte'
  import { notify } from '../lib/ui'
  import type { AdminUser, AdminBadge, AdminOverview } from '../lib/types'
  import { garderPlace } from '../lib/place.svelte'

  let { section }: { section?: string } = $props()
  const current = $derived(adminSection(section, app.adminSections, aTraiter.lignes.length > 0))
  const label = $derived(app.adminSections.find((s) => s.id === current)?.label ?? '')
  const title = $derived(titreSection(label))

  const UPDATES = adresseMisesAJour()
  let query = $state(router.parametre('q'))
  const users = new Lecture(() => api.adminUsers(query.trim()))
  const resume = new Lecture(() => api.adminOverview())
  const badges = new Lecture(() => api.adminBadges())
  const chiffres = new Lecture(() => api.adminStats(), 'Impossible de lire les chiffres pour le moment.')
  const direct = new Lecture(() => api.adminLive(), 'Impossible de savoir qui est là pour le moment.')
  const journal = new Lecture(() => api.adminLog())
  const erreurs = new Lecture(() => api.adminErrors())
  const ov = $derived(resume.data)
  const stats = $derived(chiffres.data)
  const live = $derived(direct.data)
  let installers = $state({ windows: '…', android: '…' })

  const fail = (e: unknown) => notify.error(e, 'L’action n’a pas abouti. Réessaie.')
  const act = async (f: () => Promise<unknown>, reload: () => Promise<unknown>) => { try { await f(); await reload() } catch (e) { fail(e) } }
  const when = (d: string) => new Date(d).toLocaleString('fr-FR', { dateStyle: 'short', timeStyle: 'short' })
  const yes = (b: boolean) => (b ? 'configuré' : 'non configuré')
  const mb = (n: number) => `${Math.round(n / (1 << 20))} Mo`
  const num = (n: number) => n.toLocaleString('fr-FR')
  const usage = $derived(stats && ov?.config.settings.max_storage ? Math.min(100, (stats.storage_bytes / ov.config.settings.max_storage) * 100) : null)
  const version = (file: string) =>
    fetch(`${UPDATES}/${file}`).then((r) => r.json()).then((j) => String(j.version ?? '—')).catch(() => '—')

  const suspend = async (u: AdminUser) =>
    (u.suspended || (await confirmer({ titre: 'Suspendre le compte', message: `Suspendre ${u.pseudo} ? Il ne pourra plus utiliser Plbls.`, action: 'Suspendre', destructif: true }))) && act(() => api.suspendUser(u.id, !u.suspended), users.lire)
  const dropServer = async (id: string, name: string) =>
    (await confirmer({ titre: 'Supprimer le serveur', message: `Supprimer définitivement le serveur « ${name} » et tous ses messages ?`, action: 'Supprimer le serveur', destructif: true, saisie: { label: 'Saisis le nom du serveur pour confirmer', exiger: name } })) && act(() => api.adminDeleteServer(id), resume.lire)

  const mot = $derived(router.parametre('q').trim().toLocaleLowerCase('fr'))
  const contient = (...champs: (string | number)[]) => !mot || champs.join(' ').toLocaleLowerCase('fr').includes(mot)
  const serveursTrouves = $derived((ov?.servers ?? []).filter((s) => contient(s.name)))
  const actions = $derived((journal.data ?? []).filter((l) => contient(l.actor, l.action, l.target)))
  const enErreur = $derived((erreurs.data ?? []).filter((e) => contient(e.status, e.method, e.path)))
  const PAGE = 50
  const inscrits = $derived(stats?.users ?? null)

  const filtre = (label: string, placeholder: string) => ({ label, placeholder, valeur: router.parametre('q'), oninput: (v: string) => router.regler({ q: v }) })
  const recherche = $derived(
    current === 'users' ? { label: 'Rechercher par nom, pseudo ou adresse', placeholder: 'Nom, pseudo ou adresse', valeur: query, delai: 300, oninput: (v: string) => (query = v), onrecherche: (v: string) => { router.regler({ q: v.trim() }); void users.recommencer() } }
      : current === 'servers' ? filtre('Rechercher un serveur', 'Nom du serveur')
        : current === 'logs' ? filtre('Rechercher dans le journal', 'Personne, action ou cible')
          : undefined,
  )

  $effect(() => { if (current && current !== 'atraiter') app.adminVue = current })
  $effect(() => {
    if (current === 'users') { void users.lire(); if (app.adminSections.some((s) => s.id === 'stats')) void chiffres.lire() }
    else if (current === 'servers') void resume.lire()
    else if (current === 'badges') void badges.lire()
    else if (current === 'logs') { void journal.lire(); void erreurs.lire() }
    else if (current === 'stats') {
      void chiffres.lire()
      void resume.lire()
      void version('latest.json').then((v) => (installers.windows = v))
      void version('android.json').then((v) => (installers.android = v))
      void direct.lire()
      const t = setInterval(() => { if (live && !document.hidden) void direct.lire() }, 5000)
      return () => clearInterval(t)
    }
  })
</script>

{#snippet suivi()}<span class="adm-pt" aria-hidden="true"></span>Actualisé toutes les 5 s{/snippet}

<Entete titre={title} detail={current === 'stats' ? suivi : undefined} {recherche} />
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="adm-page" tabindex="0" use:garderPlace>
  {#if current === 'atraiter'}
    <ATraiter page />

  {:else if current === 'users'}
    <section class="v-card adm-card">
      {#if users.data}
      <div class="adm-scroll">
        <table class="adm-tb">
          <thead><tr><th scope="col">Pseudo</th><th scope="col">Inscrit</th><th scope="col">Activité</th><th scope="col"><span class="adm-sr">Actions</span></th></tr></thead>
          <tbody>
            {#each users.data as u (u.id)}
              <tr class:off={u.suspended}>
                <td class="adm-nom"><b>{u.pseudo}</b>{#if u.name}<br /><span class="adm-doux">{u.name}</span>{/if}{#if u.admin}{' '}<Etiquette>administrateur</Etiquette>{/if}{#if u.suspended}{' '}<span class="v-tag dgr"><Icon name="interdit" size={12} />suspendu</span>{/if}</td>
                <td class="adm-doux"><span class="adm-seul">Inscrit le&nbsp;</span>{new Date(u.created_at).toLocaleDateString('fr-FR')}</td>
                <td class="adm-doux">{pluriel(u.servers, 'serveur')} · {pluriel(u.messages, 'message')}</td>
                <td class="adm-act">{#if u.sub && app.adminSections.some((s) => s.id === 'acces')}<a class="plbls-button plbls-button--compact plbls-button--discret" href={hrefs.admin('acces', '', `compte=${encodeURIComponent(u.sub)}`)}>Voir ses droits</a>{/if}{#if u.suspended || !u.admin}<button class="plbls-button plbls-button--compact" class:plbls-button--contour={!u.suspended} onclick={() => suspend(u)}>{u.suspended ? 'Rétablir' : 'Suspendre'}</button>{/if}</td>
              </tr>
            {:else}<tr><td colspan="4" class="adm-doux">Aucun résultat</td></tr>{/each}
          </tbody>
        </table>
      </div>
      {#if users.data.length >= PAGE}
        <p class="v-note">{#if !router.parametre('q') && inscrits !== null && inscrits > users.data.length}{users.data.length} affichés sur {inscrits}, tape un nom pour trouver les autres.{:else}{users.data.length} affichés, tape un nom pour trouver les autres.{/if}</p>
      {/if}
      {:else}<Attente erreur={users.erreur} reessayer={users.lire} />{/if}
    </section>

  {:else if current === 'servers'}
    <section class="v-card adm-card">
      {#if ov}
      <div class="adm-scroll">
        <table class="adm-tb">
          <thead><tr><th scope="col">Serveur</th><th scope="col">Membres</th><th scope="col">Messages</th><th scope="col">Dernier message</th><th scope="col"><span class="adm-sr">Actions</span></th></tr></thead>
          <tbody>
            {#each serveursTrouves as s (s.id)}
              <tr>
                <td class="adm-nom"><span class="adm-srv"><ServerIcon server={{ id: s.id, name: s.name, icon_version: 0 }} /><b>{s.name}</b></span></td>
                <td class="adm-doux">{pluriel(s.members, 'membre')} · {pluriel(s.channels, 'salon')}</td>
                <td class="adm-doux">{pluriel(s.messages, 'message')}</td>
                <td class="adm-doux">{#if s.last_message_at}<span class="adm-seul">dernier&nbsp;</span>{when(s.last_message_at)}{:else}aucun message{/if}</td>
                <td class="adm-act"><button class="plbls-button plbls-button--compact plbls-button--discret adm-dgr" onclick={() => dropServer(s.id, s.name)}>Supprimer</button></td>
              </tr>
            {:else}<tr><td colspan="5" class="adm-doux">{mot ? 'Aucun serveur ne correspond' : 'Aucun serveur'}</td></tr>{/each}
          </tbody>
        </table>
      </div>
      {:else}<Attente erreur={resume.erreur} reessayer={resume.lire} />{/if}
    </section>

  {:else if current === 'badges'}
    {#if badges.data}<BadgeAdmin badges={badges.data} reload={badges.lire} {fail} />{:else}<Attente texte="Lecture des badges…" erreur={badges.erreur} reessayer={badges.lire} />{/if}

  {:else if current === 'reports'}
    <AdminReports {fail} />

  {:else if current === 'nouveautes'}
    <NouveautesAdmin />

  {:else if current === 'evenements'}
    <EvenementsAdmin />

  {:else if current === 'limites'}
    <LimitesAdmin />

  {:else if current === 'bot'}
    <EcrireAuxGens />

  {:else if current === 'stats'}
    {#if stats}
      <div class="adm-stats">
        <div class="adm-st"><span class="v-eyebrow">Utilisateurs</span><b>{num(stats.users)}</b><span class="v-note">{stats.new_users_7d} cette semaine · {pluriel(stats.suspended, 'suspendu')}</span></div>
        <div class="adm-st"><span class="v-eyebrow">Serveurs · messages</span><b>{num(stats.servers)} · {num(stats.messages)}</b><span class="v-note">+{num(stats.messages_24h)} ces dernières 24 h</span></div>
        <div class="adm-st"><span class="v-eyebrow">Stockage</span><b>{mb(stats.storage_bytes)}</b>
          {#if usage !== null}<Progression valeur={usage} label="Stockage utilisé" />{/if}
          <span class="v-note">{#if ov}sur {Math.round(ov.config.settings.max_storage / (1 << 30))} Go · {/if}{pluriel(stats.files, 'fichier')}</span></div>
        <div class="adm-st" class:dgr={stats.errors_24h > 0}><span class="v-eyebrow">Erreurs 24 h</span><b>{stats.errors_24h}</b>{#if app.adminSections.some((s) => s.id === 'logs')}<a class="adm-voir" href={hrefs.admin('logs')}>Voir les erreurs</a>{/if}</div>
      </div>
    {:else}<Attente texte="Lecture des chiffres…" erreur={chiffres.erreur} reessayer={chiffres.lire} />{/if}
    <div class="adm-grid">
      <section class="v-card adm-card">
        <div class="adm-h"><h2 class="adm-t grow">En direct</h2>{#if live}<span class="v-mute">{pluriel(live.connections, 'connexion')} en ce moment</span>{/if}</div>
        {#if live}
          <p class="v-note">{pluriel(live.online.length, 'appareil connecté', 'appareils connectés')}</p>
          <ul class="adm-kv">
            {#each live.online as o}<li><span class="grow"><b>{o.pseudo}</b></span><Etiquette>{o.platform || '?'}</Etiquette><span class="v-mono v-mute">{o.version}</span></li>{:else}<li class="v-note">Personne</li>{/each}
          </ul>
          <h3 class="adm-t2">Salons vocaux actifs</h3>
          <ul class="adm-kv">
            {#each live.voice as v}
              <li class="adm-voc">
                <span class="adm-voc-h"><Icon name="vol" size={16} /><span class="grow">{v.server} › {v.channel}</span><span class="v-mono">{v.participants.length}</span></span>
                <ul class="adm-parts">{#each v.participants as p}<li>{p.pseudo}{#if p.screen} <span class="v-tag"><Icon name="ecran" size={12} />écran</span>{/if}{#if p.camera} <span class="v-tag"><Icon name="cam" size={12} />caméra</span>{/if}</li>{/each}</ul>
              </li>
            {:else}<li class="v-note">Aucun</li>{/each}
          </ul>
        {:else}<Attente erreur={direct.erreur} reessayer={direct.lire} />{/if}
      </section>
      {#if ov}
        <div class="adm-col">
          <section class="v-card adm-card">
            <h2 class="adm-t">Configuration</h2>
            <ul class="adm-kv">
              <li><span class="grow">Notifications du site</span><span class="v-tag" class:ok={ov.config.settings.push_web}>{yes(ov.config.settings.push_web)}</span></li>
              <li><span class="grow">Notifications Android</span><span class="v-tag" class:ok={ov.config.settings.push_android}>{yes(ov.config.settings.push_android)}</span></li>
              <li><span class="grow">Recherche de GIF</span><span class="v-tag" class:ok={ov.config.settings.giphy}>{yes(ov.config.settings.giphy)}</span></li>
              <li><span class="grow">Mesures</span><span class="v-tag" class:ok={ov.config.settings.metrics}>{ov.config.settings.metrics ? 'activées' : 'désactivées'}</span></li>
              <li class="adm-wrap"><span class="grow">Appels et partage d’écran</span><span class="v-mono adm-val">{ov.config.settings.livekit_url} · {ov.config.max_participants} personnes au plus · caméra et écran {ov.config.settings.allow_video ? 'autorisés' : 'désactivés'}{ov.config.screen_max_fps ? ` · écran ${ov.config.screen_max_height}p, ${ov.config.screen_max_fps} i/s` : ''}</span></li>
              <li><span class="grow">Stockage</span><span class="v-mono">{Math.round(ov.config.settings.max_storage / (1 << 30))} Go · fichiers {mb(ov.config.max_file_size)} max</span></li>
              <li class="adm-wrap"><span class="grow">Adresses autorisées</span><span class="v-mono adm-val">{(ov.config.settings.origins ?? []).join(', ') || '—'}</span></li>
            </ul>
          </section>
          <section class="v-card adm-card">
            <h2 class="adm-t">Versions</h2>
            <ul class="adm-kv">
              <li><span class="grow">Serveur</span><span class="v-mono">{ov.version}</span></li>
              <li><span class="grow">Site</span><span class="v-mono">{__APP_VERSION__}</span></li>
              <li><span class="grow">Application Windows</span><span class="v-mono">{installers.windows}</span></li>
              <li><span class="grow">Application Android</span><span class="v-mono">{installers.android}</span></li>
            </ul>
          </section>
        </div>
      {:else}<Attente texte="Lecture de la configuration…" erreur={resume.erreur} reessayer={resume.lire} />{/if}
    </div>

  {:else if current === 'logs'}
    <section class="v-card adm-card">
      <h2 class="adm-t">Erreurs du serveur (30 jours)</h2>
      {#if !erreurs.data}<Attente erreur={erreurs.erreur} reessayer={erreurs.lire} />
      {:else if enErreur.length}
        <p class="v-note">La dernière date du {when(enErreur[0].at).replace(' ', ' à ')}.</p>
        <details class="advanced" open={!!mot}>
          <summary>Détails techniques</summary>
          <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
          <pre class="adm-pre" tabindex="0">{#each enErreur as e}<span class="v-mute">{when(e.at)}</span>  <b>{e.status}</b>  {e.method} {e.path}{'\n'}{/each}</pre>
        </details>
      {:else}<p class="v-note">{mot ? 'Aucune erreur ne correspond' : 'Aucune erreur'}</p>{/if}
    </section>
    <section class="v-card adm-card">
      <h2 class="adm-t">Actions d’administration</h2>
      {#if journal.data}
      <div class="adm-scroll">
        <table class="adm-tb">
          <thead><tr><th scope="col">Date</th><th scope="col">Par</th><th scope="col">Action</th><th scope="col">Cible</th></tr></thead>
          <tbody>
            {#each actions as l}<tr><td class="adm-doux">{when(l.at)}</td><td><b>{l.actor}</b></td><td>{l.action}</td><td class="adm-doux">{l.target || '—'}</td></tr>{:else}<tr><td colspan="4" class="adm-doux">{mot ? 'Aucune action ne correspond' : 'Aucune action'}</td></tr>{/each}
          </tbody>
        </table>
      </div>
      {:else}<Attente erreur={journal.erreur} reessayer={journal.lire} />{/if}
    </section>

  {:else if current === 'vigie'}
    <VigieAdmin />

  {:else if current === 'grenier'}
    <GrenierAdmin />

  {:else if current === 'sentinelle'}
    <SentinelleAdmin />

  {:else if current === 'acces'}
    <AccesAdmin />

  {:else if current === 'composants'}
    <EspaceDiffere dedans charger={() => import('@plbls/ui-svelte/vitrine')} />
  {/if}
</div>

<style>
  .adm-pt { display: inline-block; width: 8px; height: 8px; margin-right: 6px; border-radius: 50%; background: var(--ok); }
  .adm-page { container: adm / inline-size; flex: 1; min-height: 0; overflow: auto; display: flex; flex-direction: column; gap: 20px; padding: 24px; background: var(--papier); scrollbar-width: thin; }
  .adm-page:focus-visible { outline: none; box-shadow: var(--anneau-in); }
  .adm-card { display: flex; flex-direction: column; gap: 12px; min-width: 0; }
  .adm-h { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .adm-t { margin: 0; font-family: var(--f-titre); font-size: 20px; font-weight: 700; letter-spacing: -0.02em; }
  .adm-t2 { margin: 10px 0 0; font-family: var(--f-titre); font-size: 17px; font-weight: 700; }
  .adm-scroll { position: relative; overflow-x: auto; }
  .adm-tb { width: 100%; border-collapse: collapse; font-size: 14px; }
  .adm-tb th { padding: 8px 10px; border-bottom: 1px solid var(--trait); color: var(--gris); font-family: var(--f-mono); font-size: var(--t-min); font-weight: 600; letter-spacing: 0.08em; text-align: left; text-transform: uppercase; white-space: nowrap; }
  .adm-tb td { padding: 10px; border-bottom: 1px solid var(--trait); vertical-align: middle; }
  .adm-tb tbody tr:last-child td { border-bottom: 0; }
  .adm-tb tr.off td { background: var(--danger-fond); }
  .adm-act { text-align: right; white-space: nowrap; }
  .adm-act .plbls-button, .adm-tb td :global(.v-tag), .adm-kv .v-mono, :global(.entete-detail:has(.adm-pt)) { font-size: 14px; }
  .adm-doux { color: var(--gris); text-wrap: balance; }
  .adm-seul { display: none; }
  .adm-voir { display: inline-flex; align-items: center; align-self: flex-start; min-height: max(24px, var(--cible)); color: var(--encre); font-size: 14px; }
  .adm-sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
  .adm-dgr { color: var(--danger); }
  .adm-srv { display: inline-flex; align-items: center; gap: 8px; }
  .adm-srv :global(.sv-icon) { width: 28px; height: 28px; border-radius: 9px; font-size: var(--t-min); }
  .adm-stats { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 14px; }
  .adm-st { display: flex; flex-direction: column; gap: 4px; padding: 18px; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); min-width: 0; }
  .adm-st b { font-family: var(--f-titre); font-size: 34px; letter-spacing: -0.04em; line-height: 1.1; overflow-wrap: anywhere; }
  .adm-st :global(.v-prog) { margin-top: 6px; }
  .adm-st.dgr { box-shadow: inset 0 0 0 1.5px var(--danger); }
  .adm-st.dgr .v-eyebrow, .adm-st.dgr b { color: var(--danger); }
  .adm-grid { display: grid; grid-template-columns: minmax(0, 1.2fr) minmax(0, 1fr); gap: 20px; align-items: start; }
  .adm-col { display: flex; flex-direction: column; gap: 20px; min-width: 0; }
  .adm-kv { list-style: none; margin: 0; padding: 0; }
  .adm-kv > li { display: flex; align-items: center; gap: 10px; padding: 8px 0; border-bottom: 1px solid var(--trait); font-size: 14px; }
  .adm-kv > li:last-child { border-bottom: 0; }
  .adm-kv > li > .grow { color: var(--encre-2); }
  .adm-wrap { flex-wrap: wrap; }
  .adm-val { overflow-wrap: anywhere; text-align: right; }
  .adm-voc { flex-direction: column; align-items: stretch; }
  .adm-voc-h { display: flex; align-items: center; gap: 8px; }
  .adm-parts { margin: 4px 0 0; padding-left: 24px; display: flex; flex-direction: column; gap: 2px; color: var(--encre-2); }
  .adm-pre { margin: 0; padding: 12px; overflow: auto; max-height: 24rem; border-radius: var(--r); background: var(--papier-2); color: var(--encre); font-family: var(--f-mono); font-size: 14px; line-height: 1.6; white-space: pre-wrap; overflow-wrap: anywhere; }
  .adm-pre:focus-visible { outline: none; box-shadow: var(--anneau); }
  @media (max-width: 720px) { .adm-page { padding: 16px; } }
  @container adm (min-width: 752.02px) {
    .adm-tb td.adm-doux:not(:last-child) { white-space: nowrap; }
    .adm-nom { overflow-wrap: anywhere; }
  }
  @container adm (min-width: 900px) { .adm-stats { grid-template-columns: repeat(4, minmax(0, 1fr)); } }
  @container adm (max-width: 460px) { .adm-stats { grid-template-columns: minmax(0, 1fr); } }
  @container adm (max-width: 752px) {
    .adm-grid { grid-template-columns: minmax(0, 1fr); }
    .adm-act { white-space: normal; }
    .adm-act .plbls-button { white-space: nowrap; }
  }
  @container adm (max-width: 688px) {
    .adm-tb, .adm-tb tbody, .adm-tb td { display: block; }
    .adm-tb thead { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
    .adm-tb tr { display: flex; flex-wrap: wrap; align-items: center; gap: 2px 12px; padding: 12px 0; border-bottom: 1px solid var(--trait); }
    .adm-tb tbody tr:last-child { border-bottom: 0; }
    .adm-tb td { padding: 0; border: 0; overflow-wrap: anywhere; }
    .adm-tb tr.off { margin-inline: -8px; padding-inline: 8px; border-radius: var(--r); background: var(--danger-fond); }
    .adm-tb tr.off td { background: none; }
    .adm-tb td.adm-nom, .adm-tb td.adm-act { flex-basis: 100%; }
    .adm-act { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 8px; margin-top: 4px; }
    .adm-seul { display: inline; }
  }
</style>
