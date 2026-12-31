<script lang="ts">
  import Identifiants from './Identifiants.svelte'
  import PersonnesBloquees from '../../../apps/estompe/components/PersonnesBloquees.svelte'
  import SuppressionCompte from './SuppressionCompte.svelte'
  import LiensLegaux from '../../../socle/components/LiensLegaux.svelte'
  import { garderPlace } from '../../../socle/lib/place.svelte'
  import { evenements } from '../../../apps/estompe/lib/evenement.svelte'
  import { confirmer, Alerte, Icon, Interrupteur, Bouton, BoutonFichier, ChampRecherche, PanneauReglages, reglagesEnListe, Segments } from '@plbls/ui-svelte'
  import { lieux } from '../lib/lieux'
  import { classer } from '../../../apps/estompe/lib/search'
  import { app } from '../../../apps/estompe/lib/store.svelte'
  import { hrefs, router } from '../../../socle/lib/route.svelte'
  import CameraPreview from '../../../apps/estompe/components/CameraPreview.svelte'
  import CameraFxControls from '../../../apps/estompe/components/CameraFxControls.svelte'
  import CameraOverlayControls from '../../../apps/estompe/components/CameraOverlayControls.svelte'
  import type { ModeNav } from '../../../socle/lib/rail'
  import { prefs, type Density, type Theme, type NoiseMode, type ScreenRes, type CameraQuality } from '../../../socle/lib/prefs.svelte'
  import { avatars } from '../../../apps/estompe/blocks/avatars/avatars.svelte'
  import IconCrop from '../../../apps/estompe/components/IconCrop.svelte'
  import { api } from '../../../apps/estompe/lib/api'
  import Avatar from '../../../apps/estompe/components/Avatar.svelte'
  import { SCREEN_FPS, voice } from '../../../apps/estompe/blocks/vocal/voice.svelte'
  import { micTest, MIC_TEST_MAX_S } from '../../../apps/estompe/lib/mictest.svelte'
  import { onDestroy, onMount } from 'svelte'
  import { logout } from '../../../socle/lib/auth'
  import { touchesLisibles } from '../../../socle/lib/touches'
  import { notify } from '../../../socle/lib/ui'
  import { platform } from '../../../socle/lib/platform'
  import { updater } from '../lib/updater.svelte'
  import { SANS_MESSAGERIE, searchSettings, SETTINGS_ICONS, SETTINGS_TABS, type SettingsTab } from '../../../socle/lib/settings.svelte'
  import SettingsNotifications from '../../../apps/estompe/blocks/notifications/SettingsNotifications.svelte'
  import SaisieTouche from '../../../socle/components/SaisieTouche.svelte'
  import SettingsDictee from '../../../apps/estompe/components/SettingsDictee.svelte'
  import SettingsDebug from './SettingsDebug.svelte'
  import SettingsSons from '../../../apps/estompe/components/SettingsSons.svelte'
  import SettingsTelechargements from './SettingsTelechargements.svelte'
  import { servicesInscrits } from '../../../socle/registre'
  import SettingsRaccourcis from './SettingsRaccourcis.svelte'
  import { config } from '../../../socle/lib/config'
  import SettingsReports from '../signalements/SettingsReports.svelte'
  import SettingsNouveautes from './nouveautes/SettingsNouveautes.svelte'
  import { nouveautes } from '../../../apps/estompe/lib/nouveautes.svelte'

  const { settingsUpdate: Update, settingsPtt: Ptt, settingsShare: Share, settingsVoice: Player } = platform.slots
  const pages = $derived((platform.slots.settingsPages ?? []).filter((p) => p.visible()))
  import { transcriptionOn } from '../../../apps/estompe/blocks/transcription/transcript'

  let { section, onclose }: { section?: string; onclose: () => void } = $props()

  const discussions = $derived(app.phase !== 'sections')
  const moi = $derived(discussions ? app.pseudo : app.compte.nom)
  const permis = (t: string) => discussions || SANS_MESSAGERIE.includes(t)
  const valid = (t = '') => permis(t) && (SETTINGS_TABS.some((x) => x.id === t) || pages.some((p) => p.id === t))
  const tab = $derived(valid(section) ? section! : valid(prefs.settingsTab) ? prefs.settingsTab : 'account')
  const page = $derived(pages.find((p) => p.id === tab))
  const nom = $derived(page?.label ?? SETTINGS_TABS.find((t) => t.id === tab)?.label ?? '')
  let query = $state('')
  const found = $derived(searchSettings(query, pages, platform.slots.settingsIndex).filter((t) => permis(t.id)))
  const ailleurs = $derived(query.trim() ? classer(lieux().filter((l) => l.reglage), query, (l) => [l.label, `${l.detail} ${l.mots}`]).slice(0, 5) : [])
  function premier(e: SubmitEvent) {
    e.preventDefault()
    if (!query.trim()) return
    if (found.length) go(found[0].id)
    else if (ailleurs.length) router.go(ailleurs[0].href)
  }
  onMount(() => { if (!section && !reglagesEnListe()) router.remplacer(hrefs.parametres(tab)) })
  function go(t: string) {
    prefs.settingsTab = t
    prefs.save()
    if (reglagesEnListe()) router.go(hrefs.parametres(t))
    else router.remplacer(hrefs.parametres(t))
  }

  let cadrage = $state<{ file: File; serveur: string } | null>(null)
  async function envoyerPhoto(img: Blob) {
    const serveur = cadrage!.serveur
    await (serveur ? api.setServerAvatar(serveur, img) : api.setAvatar(img))
    cadrage = null
    notify.ok('Photo changée')
  }
  let avatarBusy = $state(false)
  let serverAvatarBusy = $state('')
  async function removeServerAvatar(sid: string) {
    if (!(await confirmer({ titre: 'Retirer ta photo de ce serveur ?', message: 'On y verra de nouveau ta photo habituelle. Pour remettre celle-ci, il faudra la choisir de nouveau.', action: 'Retirer la photo', destructif: true }))) return
    serverAvatarBusy = sid
    try { await api.deleteServerAvatar(sid); notify.ok('Photo retirée.') } catch (e) { notify.error(e, 'La photo n’a pas pu être retirée') } finally { serverAvatarBusy = '' }
  }
  async function removeAvatar() {
    if (!(await confirmer({ titre: 'Retirer ta photo ?', message: 'Tes initiales s’afficheront à la place. Pour remettre cette photo, il faudra la choisir de nouveau.', action: 'Retirer la photo', destructif: true }))) return
    avatarBusy = true
    try { await api.deleteAvatar(); notify.ok('Photo retirée.') } catch (e) { notify.error(e, 'La photo n’a pas pu être retirée') } finally { avatarBusy = false }
  }

  let mics = $state<MediaDeviceInfo[]>([])
  let speakers = $state<MediaDeviceInfo[]>([])
  let cams = $state<MediaDeviceInfo[]>([])
  const canSink = typeof HTMLMediaElement !== 'undefined' && 'setSinkId' in HTMLMediaElement.prototype
  let camTest = $state(false)

  async function listDevices() {
    try {
      const all = await navigator.mediaDevices.enumerateDevices()
      mics = all.filter((d) => d.kind === 'audioinput')
      speakers = all.filter((d) => d.kind === 'audiooutput')
      cams = all.filter((d) => d.kind === 'videoinput')
    } catch { /* périphériques indisponibles */ }
  }
  onMount(() => {
    const md = navigator.mediaDevices
    const relire = () => void listDevices()
    md?.addEventListener?.('devicechange', relire)
    return () => md?.removeEventListener?.('devicechange', relire)
  })
  $effect(() => {
    void [micTest.live, micTest.recording, camTest, voice.state]
    void listDevices()
  })
  const muets = $derived(mics.length > 0 && mics.every((d) => !d.label))
  async function autoriser() {
    try {
      for (const t of (await navigator.mediaDevices.getUserMedia({ audio: true })).getTracks()) t.stop()
    } catch {
      notify.fail('Le micro est bloqué : autorise-le dans les réglages du navigateur ou du téléphone.')
    }
    await listDevices()
  }

  const label = (d: MediaDeviceInfo, i: number) => d.label || `Périphérique ${i + 1}`
  const pick = (id: string) => [...mics, ...speakers, ...cams].find((d) => d.deviceId === id)?.label ?? ''
  function change(kind: 'audioinput' | 'audiooutput' | 'videoinput') {
    prefs.save()
    void voice.switchDevice(kind)
    micTest.refresh()
  }
  function noiseChanged() {
    prefs.save()
    void voice.reconfigureMic()
    micTest.refresh()
  }
  function pttChanged() {
    prefs.save()
    void voice.refreshPtt()
    micTest.refresh()
  }
  // le test s'arrête en quittant les paramètres ou en rejoignant un vocal
  onDestroy(() => micTest.reset())
  $effect(() => { if (voice.state !== 'idle') micTest.stop() })
  const dbPct = (db: number) => Math.max(0, Math.min(100, ((db + 80) / 80) * 100))
  const seuilPct = $derived(Math.round(((prefs.vadThreshold + 75) / 60) * 100))
  // Activation du micro : toujours ouvert, détection de voix ou touche à maintenir.
  const micMode = $derived(prefs.ptt ? 'ptt' : prefs.vad ? 'vad' : 'always')
  function setMicMode(m: string) {
    prefs.ptt = m === 'ptt'
    prefs.vad = m === 'vad'
    pttChanged()
  }
  const restartCamera = () => { prefs.save(); void voice.restartCamera() }

  function choisirTouche(touche: string) {
    prefs.pttKey = touche
    pttChanged()
  }

  const THEMES = [['auto', 'Système', 'suit l’appareil'], ['light', 'Clair', 'Papier'], ['sepia', 'Sépia', 'Liseuse'], ['dark', 'Sombre', 'Fusain'], ['nuit', 'Nuit', 'Violet de Virage'], ['oled', 'Noir pur', 'Écrans OLED']] as const satisfies readonly (readonly [Theme, string, string])[]
  const RESOLUTIONS_PARTAGE: { valeur: ScreenRes; label: string }[] = [{ valeur: '720p', label: '720p' }, { valeur: '1080p', label: '1080p' }, { valeur: '1440p', label: '1440p' }, { valeur: '2160p', label: '4K' }]
  const DENSITIES = [['confortable', 'Confortable'], ['compacte', 'Compacte']] as const satisfies readonly (readonly [Density, string])[]
  const NAVIGATIONS = [
    ['classique', 'Classique', 'Services et serveurs dans la même liste, salons à côté.'],
    ['arbre', 'Arbre', 'Une seule colonne : services en tuiles, salons rangés sous leur serveur.'],
    ['espaces', 'Espaces', 'Services en onglets dans une barre en haut, serveurs et salons à gauche.'],
  ] as const satisfies readonly (readonly [ModeNav, string, string])[]
</script>

<PanneauReglages titre="Paramètres" class="parametres" defile={garderPlace} pages={found.map((t) => { const extra = pages.find((p) => p.id === t.id); return { id: t.id, label: t.label, icone: extra?.icon ?? SETTINGS_ICONS[t.id as SettingsTab], badge: extra?.badge ?? (t.id === 'nouveautes' ? nouveautes.unread || undefined : undefined), detail: t.hits.slice(0, 3).join(' · ') } })}
  courante={tab} enPage={!!section} titrePage={nom} onchoisir={go} onliste={() => router.remonter(hrefs.parametres())} onfermer={onclose}>
  {#snippet avant()}
    <form class="p-cherche" role="search" onsubmit={premier}><ChampRecherche label="Chercher un réglage" bind:valeur={query} /></form>
  {/snippet}
  {#snippet suite()}
    {#if !found.length && !ailleurs.length}<p class="v-note p-vide">Aucun réglage ne correspond.</p>{/if}
    {#each ailleurs as l (l.href)}
      <button type="button" class="p-onglet" onclick={() => router.go(l.href)}>
        <Icon name={l.icone} size={18} />
        <span class="p-onglet-txt"><span>{l.label}</span><span class="p-onglet-detail v-ell">Dans {l.detail}</span></span>
      </button>
    {/each}
  {/snippet}
  {#snippet pied()}
    <LiensLegaux />{#if updater.version}<span class="p-version v-mono">Plbls {updater.version}</span>{/if}
  {/snippet}

      {#if tab === 'account'}
        <section class="p-compte">
          <Avatar pseudo={moi} userId={app.meId} size="lg" />
          <div class="p-compte-txt">
            <span class="v-note">Connecté en tant que</span>
            <strong class="p-pseudo">{moi}</strong>
            {#if discussions && app.peut('profile.avatar')}<div class="row">
              <BoutonFichier variante="plein" compact icone="envoie" accept="image/*" onfichiers={([file]) => (cadrage = { file, serveur: '' })}>Changer ma photo</BoutonFichier>
              {#if avatars.aPhoto(app.meId)}<Bouton variante="discret" compact onclick={removeAvatar} disabled={avatarBusy}>Retirer</Bouton>{/if}
            </div>{/if}
          </div>
        </section>
        <section class="p-section" aria-label="Pseudo, adresse e-mail et mot de passe">
          <div class="p-carte">
            {#if discussions}<div class="p-ligne">
              <span class="p-grow"><span class="p-nom">Pseudo : {app.pseudo}</span><span class="v-note">Pour changer de pseudo, demande à l’administrateur.</span></span>
            </div>{/if}
            <Identifiants nom={moi} />
          </div>
        </section>
        {#if app.servers.length}
          <section class="p-section">
            <h3 class="p-sec">Ta photo sur chaque serveur</h3>
            <p class="v-note">Sans photo propre à un serveur, ta photo habituelle y est utilisée.</p>
            <div class="p-carte">
              {#each app.servers as sv (sv.id)}
                <div class="p-ligne">
                  <Avatar pseudo={app.pseudo} userId={app.meId} serverId={sv.id} size="sm" />
                  <strong class="p-grow v-ell">{sv.name}</strong>
                  <BoutonFichier compact aria-label="Changer ma photo sur {sv.name}" accept="image/*" onfichiers={([file]) => (cadrage = { file, serveur: sv.id })}>Changer</BoutonFichier>
                  {#if avatars.serverVersion(app.meId, sv.id)}
                    <Bouton variante="discret" compact onclick={() => removeServerAvatar(sv.id)} disabled={serverAvatarBusy === sv.id}>Retirer</Bouton>
                  {/if}
                </div>
              {/each}
            </div>
          </section>
        {/if}
        {#if discussions}<PersonnesBloquees />{/if}
        <section class="p-ligne p-session">
          <h3 class="p-sec p-grow">Session</h3>
          <Bouton variante="contour" danger onclick={() => logout()}><Icon name="sortie" size={16} />Se déconnecter</Bouton>
        </section>
        {#if config.taniereApiUrl}<section class="p-section" aria-label="Supprimer mon compte">
          <div class="p-carte"><SuppressionCompte /></div>
        </section>{/if}

      {:else if tab === 'notifications'}
        <SettingsNotifications />

      {:else if tab === 'debug'}
        <SettingsDebug />

      {:else if tab === 'nouveautes'}
        <SettingsNouveautes />

      {:else if tab === 'reports'}
        {#if config.taniereApiUrl}<SettingsReports />{/if}

      {:else if tab === 'appearance'}
        <fieldset class="p-section">
          <legend class="p-sec">Thème</legend>
          <div class="p-choix p-choix-3">
            {#each THEMES as [id, nom, note] (id)}
              <label class="p-carte-choix" class:on={prefs.theme === id}>
                <span class="p-apercu p-apercu-{id}" aria-hidden="true"><i></i><i></i><i></i></span>
                <span class="p-choix-pied">
                  <input type="radio" name="theme" value={id} bind:group={prefs.theme} onchange={() => prefs.save()} />
                  <strong class="p-grow">{nom}</strong><span class="v-note">{note}</span>
                </span>
              </label>
            {/each}
          </div>
        </fieldset>
        {#if discussions}<fieldset class="p-section p-navigation">
          <legend class="p-sec">Navigation</legend>
          <div class="p-choix">
            {#each NAVIGATIONS as [id, nom, note] (id)}
              <label class="p-carte-choix" class:on={prefs.navigation === id}>
                <span class="p-nav-apercu p-nav-apercu-{id}" aria-hidden="true"><i></i><i></i><i></i></span>
                <span class="p-choix-pied">
                  <input type="radio" name="navigation" value={id} bind:group={prefs.navigation} onchange={() => prefs.save()} />
                  <strong class="p-grow">{nom}</strong>
                </span>
                <span class="v-note p-nav-note">{note}</span>
              </label>
            {/each}
          </div>
        </fieldset>
        <fieldset class="p-section">
          <legend class="p-sec">Densité des messages</legend>
          <div class="p-choix">
            {#each DENSITIES as [id, nom] (id)}
              <label class="p-carte-choix p-densite-{id}" class:on={prefs.density === id}>
                <span class="p-choix-pied">
                  <input type="radio" name="density" value={id} bind:group={prefs.density} onchange={() => prefs.save()} />
                  <strong>{nom}</strong>
                </span>
                <span class="p-lignes" aria-hidden="true"><i></i><i></i><i></i></span>
              </label>
            {/each}
          </div>
        </fieldset>{/if}
        <div class="p-carte">
          <Interrupteur bind:checked={prefs.showPreviews} onchange={() => prefs.save()}>Aperçu des liens</Interrupteur>
          {#if transcriptionOn()}<Interrupteur bind:checked={prefs.transcribeAuto} onchange={() => prefs.save()}>Transcrire automatiquement mes messages vocaux{#if app.transcription === 'alpha'} <span class="plbls-badge">à l’essai</span>{/if}</Interrupteur>{/if}
          <Interrupteur bind:checked={prefs.reduceMotion} onchange={() => prefs.save()} aria-describedby="p-motion-aide">Réduire les animations</Interrupteur>
          <p class="v-note p-aide" id="p-motion-aide">{prefs.reduceMotion ? 'Activé : animations réduites dans Plbls, quel que soit le réglage du système.' : 'Désactivé : suit le réglage du système.'}</p>
          {#if evenements.actif}
            <Interrupteur checked={!evenements.eteint} onchange={() => evenements.basculer()} aria-describedby="p-decor-aide">Décor « {evenements.actif.name} »</Interrupteur>
            <p class="v-note p-aide" id="p-decor-aide">Habille l'interface jusqu'au {new Date(`${evenements.actif.ends_on}T12:00`).toLocaleDateString('fr-FR', { day: 'numeric', month: 'long' })}, sur cet appareil.</p>
          {/if}
        </div>

      {:else if tab === 'voice'}
        <div class="p-grille">
          <div class="p-col">
            <section class="p-section">
              <h3 class="p-sec">Micro et sortie</h3>
              <div class="p-carte">
                {#if muets}
                  <div class="p-ligne">
                    <span class="p-grow">Autorise le micro pour choisir parmi tes appareils</span>
                    <Bouton variante="contour" compact onclick={autoriser}>Autoriser</Bouton>
                  </div>
                {:else}
                  <div class="p-ligne">
                    <label class="p-grow" for="mic">Micro</label>
                    <select id="mic" class="plbls-select" title={pick(prefs.micId)} bind:value={prefs.micId} onchange={() => change('audioinput')}>
                      <option value="">Par défaut</option>
                      {#each mics as d, i (d.deviceId)}<option value={d.deviceId}>{label(d, i)}</option>{/each}
                    </select>
                  </div>
                  {#if canSink}
                    <div class="p-ligne">
                      <label class="p-grow" for="spk">Sortie audio</label>
                      <select id="spk" class="plbls-select" title={pick(prefs.speakerId)} bind:value={prefs.speakerId} onchange={() => change('audiooutput')}>
                        <option value="">Par défaut</option>
                        {#each speakers as d, i (d.deviceId)}<option value={d.deviceId}>{label(d, i)}</option>{/each}
                      </select>
                    </div>
                  {/if}
                  <div class="p-ligne">
                    <label class="p-grow" for="cam">Caméra</label>
                    <select id="cam" class="plbls-select" title={pick(prefs.cameraId)} bind:value={prefs.cameraId} onchange={() => change('videoinput')}>
                      <option value="">Par défaut</option>
                      {#each cams as d, i (d.deviceId)}<option value={d.deviceId}>{label(d, i)}</option>{/each}
                    </select>
                  </div>
                {/if}
                <div class="p-ligne">
                  <label class="p-grow" for="gain">Volume du micro : <span class="v-mono">{prefs.micGain} %</span></label>
                  <input id="gain" type="range" min="0" max="300" step="5" bind:value={prefs.micGain} oninput={() => { void voice.setMicGain(); micTest.refresh() }} onchange={() => prefs.save()} />
                </div>
                <div class="p-ligne">
                  <label class="p-grow" for="noise">Réduction de bruit</label>
                  <select id="noise" class="plbls-select" bind:value={prefs.noise} onchange={noiseChanged}>
                    <option value={'off' satisfies NoiseMode}>Désactivée</option>
                    <option value={'standard' satisfies NoiseMode}>Standard (navigateur)</option>
                    <option value={'strong' satisfies NoiseMode}>Renforcée (tous les bruits)</option>
                  </select>
                </div>
                <div class="p-ligne">
                  <div class="p-grow">
                    <label for="micmode">Activation du micro</label>
                    {#if prefs.vad && !prefs.ptt}
                      <p class="v-note">Le micro n'émet que lorsque ta voix dépasse le seuil, réglable ici avec la jauge du test ou dans le salon vocal.</p>
                    {/if}
                  </div>
                  <select id="micmode" class="plbls-select" value={micMode} onchange={(e) => setMicMode(e.currentTarget.value)}>
                    <option value="always">Toujours ouvert</option>
                    <option value="vad">Détection de voix</option>
                    <option value="ptt">Parler en maintenant une touche</option>
                  </select>
                </div>
                {#if prefs.ptt}
                  <SaisieTouche simple label="Touche pour parler" valeur={prefs.pttKey} note={platform.pttNote} verifier={platform.globalPtt?.check} onchoisir={choisirTouche} />
                  {#if platform.globalPtt?.refus(prefs.pttKey)}<Alerte ton="attention">{platform.globalPtt.refus(prefs.pttKey)}</Alerte>{/if}
                {/if}
              </div>
            </section>

            <section class="p-section mictest">
              <h3 class="p-sec">Tester mon micro</h3>
              <div class="p-carte p-carte-pleine">
                <div class="row">
                  {#if micTest.live}
                    <Bouton compact onclick={() => micTest.stop()}>Arrêter l'écoute</Bouton>
                  {:else}
                    <Bouton compact disabled={micTest.recording || voice.state !== 'idle'} onclick={() => void micTest.startLive()}><Icon name="casque" size={16} />M'écouter en direct</Bouton>
                  {/if}
                  {#if micTest.recording}
                    <Bouton compact onclick={() => micTest.stopRecording()}>Terminer ({Math.round(micTest.elapsed)} / {MIC_TEST_MAX_S} s)</Bouton>
                  {:else}
                    <Bouton variante="contour" compact disabled={voice.state !== 'idle'} onclick={() => void micTest.record()}><span class="p-rec" aria-hidden="true"></span>M'enregistrer</Bouton>
                  {/if}
                </div>
                {#if voice.state !== 'idle'}<p class="v-note">Quitte le salon vocal pour tester ton micro.</p>{/if}
                {#if micTest.live}<p class="v-note">Sans casque, tu risques un écho : baisse le son ou mets un casque.</p>{/if}
                {#if micTest.recording && prefs.ptt}<p class="v-note">Maintiens <kbd>{touchesLisibles(prefs.pttKey)}</kbd> pour enregistrer.</p>{/if}
                {#if micTest.error}<p class="small p-erreur" role="alert">{micTest.error}</p>{/if}
                {#if micTest.live || micTest.recording || voice.state !== 'idle'}
                  {@const inCall = voice.state !== 'idle'}
                  {@const lvl = inCall ? voice.level : micTest.level}
                  {@const act = inCall ? voice.level > prefs.vadThreshold : micTest.active}
                  <div class="meter" role="meter" aria-label="Niveau du micro" aria-valuemin="-80" aria-valuemax="0" aria-valuenow={Math.max(-80, lvl)}>
                    <div class="meter-fill" class:over={act} class:under={!act} style:width="{dbPct(lvl)}%"></div>
                    <div class="meter-mark" style:left="{dbPct(prefs.vadThreshold)}%"></div>
                  </div>
                  <label class="p-seuil v-note">
                    <span class="row"><span class="p-grow">Seuil de voix : <b class="v-mono">{seuilPct} %</b></span><span class="v-tag" class:ok={act}>{#if act}<Icon name="onde" size={14} />{/if}{act ? 'voix détectée' : 'silence'}</span></span>
                    <input type="range" min="-75" max="-15" step="1" bind:value={prefs.vadThreshold} onchange={() => prefs.save()} aria-label="Seuil de détection de voix" aria-valuetext="{seuilPct} %" />
                  </label>
                {/if}
                {#if micTest.clip}
                  <span class="v-lbl">Réécouter le même enregistrement</span>
                  <div class="row">
                    {#each [['off', 'Désactivée'], ['standard', 'Standard'], ['strong', 'Renforcée']] as const as [m, l] (m)}
                      <button class="plbls-button plbls-button--compact" class:plbls-button--contour={micTest.playing !== m} class:v-rose={micTest.playing === m} onclick={() => (micTest.playing === m ? micTest.stop() : micTest.play(m))}>{micTest.playing === m ? 'Stop' : 'Réécouter'} · {l}</button>
                    {/each}
                  </div>
                  <p class="v-note">Même enregistrement, trois niveaux de réduction de bruit. Il reste sur cet appareil.</p>
                {/if}
              </div>
            </section>

            {#if platform.dictee}<SettingsDictee />{/if}
            {#if Ptt || Player}
              <div class="p-carte">
                {#if Ptt}<Ptt />{/if}
                {#if Player}<Player />{/if}
              </div>
            {/if}
          </div>

          <div class="p-col">
            <section class="p-section">
              <h3 class="p-sec">Caméra et partage d'écran</h3>
              <div class="p-carte">
                <Interrupteur bind:checked={prefs.watchAuto} onchange={() => { prefs.watchAutoSet = true; prefs.save() }}>Ouvrir tout seul les partages d’écran (sinon : bouton « Regarder » sur chacun)</Interrupteur>
                <div class="p-ligne">
                  <label class="p-grow" for="cq">Qualité de la caméra</label>
                  <select id="cq" class="plbls-select" bind:value={prefs.cameraQuality} onchange={restartCamera}>
                    <option value={'360p' satisfies CameraQuality}>360p (connexion faible)</option>
                    <option value={'720p' satisfies CameraQuality}>720p (recommandé)</option>
                    <option value={'1080p' satisfies CameraQuality}>1080p (connexion rapide)</option>
                  </select>
                </div>
                <div class="p-ligne">
                  <span class="p-grow">Résolution du partage d'écran</span>
                  <Segments mode="radios" label="Résolution du partage d'écran" bind:valeur={prefs.screenRes} options={RESOLUTIONS_PARTAGE} onchange={() => prefs.save()} />
                </div>
                <div class="p-ligne">
                  <span class="p-grow">Images par seconde du partage</span>
                  <Segments mode="radios" label="Images par seconde du partage" bind:valeur={prefs.screenFps} options={SCREEN_FPS.map((f) => ({ valeur: f, label: String(f) }))} onchange={() => prefs.save()} />
                </div>
                <Interrupteur bind:checked={prefs.screenAudio} onchange={() => prefs.save()}>Partager aussi le son de l'écran (si le navigateur le permet)</Interrupteur>
                <Interrupteur bind:checked={prefs.shareListening} onchange={() => prefs.save()}>Afficher ce que j'écoute (« 🎵 Écoute … » dans l'activité ; personne ne le voit sinon)</Interrupteur>
                {#if Share}<Share />{/if}
              </div>
            </section>

            <section class="p-section">
              <h3 class="p-sec">Arrière-plan de la caméra</h3>
              <div class="p-carte">
                {#if !voice.camera}
                  {#if camTest}
                    <div class="p-apercu-cam"><CameraPreview /></div>
                    <Bouton variante="contour" compact onclick={() => (camTest = false)}><Icon name="x" size={16} />Arrêter l'aperçu</Bouton>
                  {:else}
                    <Bouton compact onclick={() => (camTest = true)}><Icon name="cam" size={16} />Tester ma caméra</Bouton>
                  {/if}
                {/if}
                <CameraFxControls />
                <CameraOverlayControls />
              </div>
            </section>
          </div>
        </div>

      {:else if page}
        <page.page />

      {:else if tab === 'sons'}
        <SettingsSons />
      {:else if tab === 'app'}
        {#if Update}
          <div class="p-carte p-carte-pleine">
            <Update />
          </div>
        {/if}
        <SettingsTelechargements />
        {#each servicesInscrits() as { id, carteApplication: Carte } (id)}{#if Carte}<Carte />{/if}{/each}
        <SettingsRaccourcis />
      {/if}
</PanneauReglages>

{#if cadrage}<IconCrop file={cadrage.file} titre="Cadrer ta photo" echec="Ta photo n’a pas pu être envoyée. Réessaie dans un instant." onclose={() => (cadrage = null)} onconfirm={envoyerPhoto} />{/if}
