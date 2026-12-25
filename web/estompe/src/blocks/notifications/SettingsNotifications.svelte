<script lang="ts">
  import { Alerte, Icon, Interrupteur, Bouton } from '@plbls/ui-svelte'
  import { app } from '../../lib/store.svelte'
  import { prefs } from '../../lib/prefs.svelte'
  import { isVoiceKind, type NotifyLevel, type NotifySettings } from '../../lib/types'
  import { api, ApiError } from '../../lib/api'
  import { notify } from '../../lib/ui'
  import { platform } from '../../lib/platform'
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
      notify.error(e, e instanceof ApiError && e.status === 404 ? 'Aucun abonnement push : réactive l\'interrupteur.' : 'Envoi du test impossible')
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
    denied: ['Permission refusée', 'bad'], unavailable: ['Non disponible sur ce serveur', 'bad'],
  } as const
  const FIX = {
    denied: 'Autorise les notifications pour Plbls dans les réglages du navigateur ou du téléphone, puis réactive l\'interrupteur.',
    unavailable: 'Le serveur n\'a pas de configuration pour les notifications push : l\'administrateur doit la renseigner.',
    unsupported: 'Cet appareil ou ce navigateur ne prend pas en charge cette notification.',
  } as const

  // Niveaux par serveur, puis par salon : seuls les salons qui diffèrent du serveur sont listés.
  let sid = $state(app.servers[0]?.id ?? '')
  const srv = $derived(app.servers.find((s) => s.id === sid) ?? app.servers[0])
  const channels = $derived((srv ? app.details[srv.id]?.channels : undefined)?.filter((c) => !isVoiceKind(c.kind)) ?? [])
  const ns = $derived(app.notifySettings)
  let relecture = $state(false)
  async function relire() {
    relecture = true
    await app.loadNotifySettings()
    relecture = false
  }
  if (!app.notifyLus) void relire()
  const custom = $derived(channels.filter((c) => ns.levels[c.id]))
  const save = (patch: Partial<NotifySettings>) => app.saveNotifySettings(patch).catch(() => notify.info('Impossible d\'enregistrer les réglages.'))
  const setLevel = (id: string, v: string) => {
    const levels = { ...ns.levels }
    if (v) levels[id] = v as NotifyLevel
    else delete levels[id]
    void save({ levels })
  }
  const TYPES = [
    ['dm', 'Messages privés'], ['mention', 'Mentions'], ['channel', 'Messages de salon'], ['voice', 'Activité vocale'],
  ] as const
  const dnd = $derived(app.statuses[app.meId] === 'dnd')
  const toggleDnd = (coche: boolean) => app.setStatus(coche ? 'dnd' : 'online').catch(() => notify.info('Impossible de changer le statut.'))
</script>

{#snippet state(s: keyof typeof SAY)}
  <span class="set-state {SAY[s][1]}">{#if s === 'on'}<Icon name="ok" size={14} />{:else if SAY[s][1] === 'bad'}<Icon name="alerte" size={14} />{/if}{SAY[s][0]}</span>{#if s in FIX}<p class="v-note">{FIX[s as keyof typeof FIX]}</p>{/if}
{/snippet}
{#snippet levels(id: string, label: string, unset: string)}
  <div class="p-ligne">
    <label class="p-grow" for={'nl-' + id}>{label}</label>
    <select id={'nl-' + id} class="plbls-select" disabled={!app.notifyLus} value={ns.levels[id] ?? ''} onchange={(e) => setLevel(id, e.currentTarget.value)}>
      <option value="">{unset}</option>
      <option value="all">Tous les messages</option>
      <option value="mentions">Mentions seulement</option>
      <option value="none">Rien</option>
    </select>
  </div>
{/snippet}

{#if !app.notifyLus && !relecture}
  <Alerte ton="danger">Tes réglages n’ont pas pu être lus. Réessaie dans un instant.
    {#snippet action()}<Bouton variante="contour" compact onclick={relire}>Réessayer</Bouton>{/snippet}
  </Alerte>
{/if}
<div class="p-grille">
  <div class="p-col">
    <section class="p-section">
      <h3 class="p-sec">Notifications</h3>
      <div class="p-carte p-carte-pleine">
        <Interrupteur checked={desk === 'on'} disabled={busy || desk === 'unsupported'} onchange={toggleNotifications}><strong>Messages privés et mentions</strong></Interrupteur>
        {@render state(desk)}
        {#if driver.hint?.()}<p class="v-note">{driver.hint()}</p>{/if}
        {#if desk === 'on' && (push === 'off' || push === 'unavailable')}<p class="v-note">Application fermée : {push === 'unavailable' ? 'non disponible sur ce serveur' : 'inactif sur cet appareil'}.</p>{/if}
        {#if desk === 'on' && push === 'on' && driver.testable}<button class="plbls-button plbls-button--compact plbls-button--contour notif-test" disabled={busy} onclick={testPush}>Envoyer une notification de test</button>{/if}
      </div>
    </section>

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

  <div class="p-col">
    <section class="p-section">
      <h3 class="p-sec">Par serveur et par salon</h3>
      <p class="v-note">Défaut : mentions seulement (tous les messages en privé).</p>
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
          {@render levels(srv.id, `Tout le serveur ${srv.name}`, 'Par défaut (mentions seulement)')}
          <Interrupteur checked={(ns.ignore_group ?? []).includes(srv.id)} disabled={!app.notifyLus} onchange={(coche) => save({ ignore_group: coche ? [...new Set([...(ns.ignore_group ?? []), srv.id])] : (ns.ignore_group ?? []).filter((i) => i !== srv.id) })}>Ignorer @everyone et @here sur ce serveur</Interrupteur>
          <details class="notif-salons" open={custom.length > 0}>
            <summary>Salons{custom.length ? ` (${custom.length} personnalisé${custom.length > 1 ? 's' : ''})` : ''}</summary>
            <div class="notif-liste">
              {#each custom as ch (ch.id)}
                <div class="notif-salon">
                  {@render levels(ch.id, `#${ch.name}`, 'Comme le serveur')}
                  <Bouton variante="discret" compact disabled={!app.notifyLus} onclick={() => setLevel(ch.id, '')}>Réinitialiser</Bouton>
                </div>
              {/each}
              {#if channels.length > custom.length}
                <div class="p-ligne">
                  <label class="p-grow" for="nl-add">Régler un autre salon</label>
                  <select id="nl-add" class="plbls-select" disabled={!app.notifyLus} value="" onchange={(e) => { setLevel(e.currentTarget.value, 'all'); e.currentTarget.value = '' }}>
                    <option value="">Choisir un salon…</option>
                    {#each channels.filter((c) => !ns.levels[c.id]) as ch (ch.id)}<option value={ch.id}>#{ch.name}</option>{/each}
                  </select>
                </div>
              {/if}
            </div>
          </details>
        </div>
      {:else}
        <p class="v-note">Rejoins un serveur pour régler ses notifications.</p>
      {/if}
    </section>

    {#if Extra}<div class="p-carte"><Extra /></div>{/if}
  </div>
</div>

<style>
  .notif-test { align-self: flex-start; }
  .notif-salons summary { cursor: pointer; font-size: 13px; font-weight: 600; color: var(--encre-2); border-radius: var(--r-xs); }
  .notif-salons summary:focus-visible { outline: none; box-shadow: var(--anneau); }
  .notif-liste { display: flex; flex-direction: column; gap: 4px; margin-top: 8px; }
  .notif-salon { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 8px; }
  .notif-salon > :global(.p-ligne) { flex: 1 1 240px; padding: 8px 0; }
</style>
