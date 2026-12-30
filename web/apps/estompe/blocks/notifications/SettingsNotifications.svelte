<script lang="ts">
  import { Alerte, Icon, Interrupteur, Bouton } from '@plbls/ui-svelte'
  import { app } from '../../lib/store.svelte'
  import { prefs } from '../../../../socle/lib/prefs.svelte'
  import type { NotifySettings } from '../../lib/types'
  import NiveauxServeur from './NiveauxServeur.svelte'
  import { api, ApiError } from '../../lib/api'
  import { notify } from '../../../../socle/lib/ui'
  import { platform } from '../../../../socle/lib/platform'
  import { pushState } from './push'

  const driver = platform.notifications
  const Extra = platform.slots.settingsNotifications

  const denied = () => typeof Notification !== 'undefined' && Notification.permission === 'denied'
  let blocked = $state(denied())

  // Un seul interrupteur : actif seulement si la permission le permet vraiment ; le push (app fermée) s'y abonne là où la plateforme le gère.
  const deskSupported = driver.supported()
  const desk = $derived(!deskSupported ? 'unsupported' : prefs.desktopNotifications ? (blocked ? 'denied' : 'on') : 'off')
  let subscribed = $state(false)
  let serverOff = $state(false)
  let busy = $state(false)
  const supported = driver.push?.supported() ?? false
  const push = $derived(pushState({ supported, subscribed, denied: false, serverOff }))
  void driver.push?.enabled().then((v) => (subscribed = v))
  if (supported && driver.push?.probeServer) api.pushKey().catch((e) => { serverOff = e instanceof ApiError && e.status === 501 })
  async function testPush() {
    busy = true
    try { await api.pushTest(); notify.info('Notification de test envoyée.') } catch (e) {
      notify.error(e, e instanceof ApiError && e.status === 404 ? 'Cet appareil n’est pas inscrit : désactive puis réactive les notifications.' : 'Envoi du test impossible')
    } finally { busy = false }
  }
  async function toggleNotifications(_: boolean, box: HTMLInputElement) {
    busy = true
    try {
      if (box.checked && !(await driver.ask())) {
        box.checked = false
        prefs.desktopNotifications = false
        notify.info('Notifications bloquées : autorise-les dans les réglages du navigateur ou du téléphone.')
      } else if (box.checked) {
        prefs.desktopNotifications = true
        if (supported) {
          try { subscribed = await driver.push!.enable() } catch (err) {
            if (err instanceof ApiError && err.status === 501) serverOff = true
            else notify.info('Notifications actives, mais impossibles application fermée.')
          }
        }
      } else {
        prefs.desktopNotifications = false
        if (supported) { await driver.push!.disable().catch(() => {}); subscribed = false }
      }
    } finally {
      blocked = denied()
      busy = false
      prefs.save()
    }
  }

  const SAY = {
    on: ['Actif', 'on'], off: ['Désactivé', ''], unsupported: ['Non disponible sur cet appareil', 'bad'],
    denied: ['Permission refusée', 'bad'], unavailable: ['Pas encore activé', 'bad'],
  } as const
  const FIX = {
    denied: 'Autorise les notifications pour Plbls dans les réglages du navigateur ou du téléphone, puis réactive l\'interrupteur.',
    unavailable: 'L’administrateur n’a pas encore activé les notifications quand l’application est fermée.',
    unsupported: 'Cet appareil ou ce navigateur ne prend pas en charge cette notification.',
  } as const

  // Niveaux par serveur, puis par salon : seuls les salons qui diffèrent du serveur sont listés.
  let sid = $state(app.servers[0]?.id ?? '')
  const srv = $derived(app.servers.find((s) => s.id === sid) ?? app.servers[0])
  const ns = $derived(app.notifySettings)
  let relecture = $state(false)
  async function relire() {
    relecture = true
    await app.loadNotifySettings()
    relecture = false
  }
  if (!app.notifyLus) void relire()
  const save = (patch: Partial<NotifySettings>) => app.saveNotifySettings(patch).catch((e) => notify.error(e, 'Ce réglage n’a pas pu être enregistré'))
  const TYPES = [
    ['dm', 'Messages privés'], ['mention', 'Mentions'], ['channel', 'Messages de salon'], ['voice', 'Activité vocale'],
  ] as const
  const dnd = $derived(app.statuses[app.meId] === 'dnd')
  const toggleDnd = (coche: boolean) => app.setStatus(coche ? 'dnd' : 'online').catch((e) => notify.error(e, 'Ton statut n’a pas pu être changé'))
</script>

{#snippet state(s: keyof typeof SAY)}
  <span class="set-state {SAY[s][1]}">{#if s === 'on'}<Icon name="ok" size={14} />{:else if SAY[s][1] === 'bad'}<Icon name="alerte" size={14} />{/if}{SAY[s][0]}</span>{#if s in FIX}<p class="v-note">{FIX[s as keyof typeof FIX]}</p>{/if}
{/snippet}
{#if !app.notifyLus && !relecture}
  <Alerte ton="danger">Tes réglages n’ont pas pu être lus. Réessaie dans un instant.
    {#snippet action()}<Bouton variante="contour" compact onclick={relire}>Réessayer</Bouton>{/snippet}
  </Alerte>
{/if}
<div class="p-grille">
  <div class="p-col">
    <section class="p-section">
      <h3 class="p-sec">Sur cet appareil</h3>
      <div class="p-carte p-carte-pleine">
        <Interrupteur checked={desk === 'on'} disabled={busy || desk === 'unsupported'} onchange={toggleNotifications}><strong>Notifications sur cet appareil</strong></Interrupteur>
        {@render state(desk)}
        {#if driver.hint?.()}<p class="v-note">{driver.hint()}</p>{/if}
        {#if desk === 'on' && (push === 'off' || push === 'unavailable')}<p class="v-note">Application fermée : {push === 'unavailable' ? 'pas encore activé' : 'inactif sur cet appareil'}.</p>{/if}
        {#if desk === 'on' && push === 'on' && driver.testable}<button class="plbls-button plbls-button--compact plbls-button--contour notif-test" disabled={busy} onclick={testPush}>Envoyer une notification de test</button>{/if}
      </div>
    </section>

    <section class="p-section">
      <h3 class="p-sec">Par serveur et par salon</h3>
      <p class="v-note">Sans réglage : seulement quand on te mentionne (tous les messages en privé).</p>
      {#if srv}
        <div class="p-carte">
          {#if app.servers.length > 1}
            <div class="p-ligne">
              <label class="p-grow" for="nl-server">Serveur</label>
              <select id="nl-server" class="plbls-select" bind:value={sid}>
                {#each app.servers as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
              </select>
            </div>
          {/if}
          {#key srv.id}<NiveauxServeur sid={srv.id} nom={srv.name} />{/key}
        </div>
      {:else}
        <p class="v-note">Rejoins un serveur pour régler ses notifications.</p>
      {/if}
    </section>

    {#if Extra}<div class="p-carte"><Extra /></div>{/if}
  </div>

  <div class="p-col">
    <section class="p-section">
      <h3 class="p-sec">Ne pas déranger</h3>
      <div class="p-carte">
        <Interrupteur checked={dnd} onchange={toggleDnd}>Couper toutes les notifications (statut « Ne pas déranger »)</Interrupteur>
      </div>
    </section>

    <section class="p-section">
      <h3 class="p-sec">Types de notifications</h3>
      <p class="v-note">Réglages enregistrés sur ton compte, identiques sur tous tes appareils.</p>
      <div class="p-carte">
        {#each TYPES as [k, label] (k)}
          <Interrupteur checked={ns.types[k]} disabled={!app.notifyLus} onchange={(coche) => save({ types: { ...ns.types, [k]: coche } })}>{label}</Interrupteur>
        {/each}
      </div>
    </section>

    <section class="p-section">
      <h3 class="p-sec">Contenu et son</h3>
      <div class="p-carte">
        <Interrupteur checked={ns.preview} disabled={!app.notifyLus} onchange={(coche) => save({ preview: coche })}>Afficher l'aperçu (auteur, salon, début du message) ; sinon « Nouveau message de … »</Interrupteur>
        <Interrupteur checked={ns.sound} disabled={!app.notifyLus} onchange={(coche) => save({ sound: coche })}>Son à la réception d'une notification</Interrupteur>
      </div>
    </section>
  </div>
</div>

<style>
  .notif-test { align-self: flex-start; }
</style>
