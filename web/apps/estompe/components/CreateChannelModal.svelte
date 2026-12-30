<script lang="ts">
  import { Modal, Icon, confirmer, Segments, Bouton } from '@plbls/ui-svelte'
  import { api } from '../lib/api'
  import { app } from '../lib/store.svelte'
  import { notify, messageOf } from '../../../socle/lib/ui'
  import { router, hrefs } from '../../../socle/lib/route.svelte'
  import { SLOW, MAX_TOPIC, channelCreate, channelNameError } from '../lib/channel-create.svelte'
  import { isVoiceKind, type Acces, type ChannelKind } from '../lib/types'
  import SalonPrive from './SalonPrive.svelte'

  let { serverId, kind: initial, after, onclose }: { serverId: string; kind: ChannelKind; after?: string; onclose: () => void } = $props()

  const ALL_KINDS: { kind: ChannelKind; label: string; hint: string; icon: 'hash' | 'volume' | 'video' | 'headphones' | 'film' }[] = [
    { kind: 'text', label: 'Texte', hint: 'Discuter par messages', icon: 'hash' },
    { kind: 'voice', label: 'Vocal', hint: 'Parler, partager son écran, regarder ensemble', icon: 'volume' },
    { kind: 'videos', label: 'Vidéos', hint: 'Partager des vidéos et organiser des séances', icon: 'video' },
    { kind: 'music', label: 'Musique', hint: 'Partager des morceaux, des listes et écouter ensemble', icon: 'headphones' },
    { kind: 'cinema', label: 'Cinéma', hint: 'Regarder un film ou une série d’Entracte ensemble, en vocal', icon: 'film' },
  ]
  // Le salon cinéma n'existe que si Entracte est branché sur l'instance.
  const KINDS = $derived(ALL_KINDS.filter((k) => k.kind !== 'cinema' || app.cinemaOn))
  const detail = $derived(app.details[serverId])
  // svelte-ignore state_referenced_locally
  let kind = $state<ChannelKind>(initial === 'cinema' && !app.cinemaOn ? 'voice' : initial)
  let name = $state('')
  let touched = $state(false)
  let acces = $state<Acces>({ private: false, roles: [], members: [] })
  let topic = $state('')
  let slowmode = $state(0)
  let userLimit = $state(0)
  let busy = $state(false)
  let serverError = $state('')

  const error = $derived(serverError || channelNameError(name, kind, detail?.channels ?? []))
  const valid = $derived(!channelNameError(name, kind, detail?.channels ?? []) && !serverError)
  const choisi = $derived(ALL_KINDS.find((k) => k.kind === kind)!)
  const icon = $derived(choisi.icon)

  async function fermer(e?: Event) {
    if (!name.trim() || busy) return onclose()
    e?.preventDefault()
    if (await confirmer({ titre: 'Abandonner ce salon ?', message: `« ${name.trim()} » n’est pas encore créé.`, action: 'Abandonner', destructif: true })) onclose()
  }

  async function create() {
    touched = true
    if (!valid || busy) return
    busy = true
    try {
      const ref = detail?.channels.find((c) => c.id === after)
      const c = await api.createChannel(serverId, {
        name: name.trim(), kind,
        ...(topic.trim() ? { topic: topic.trim() } : {}),
        ...(kind === 'text' && slowmode ? { slowmode } : {}),
        ...(isVoiceKind(kind) && userLimit ? { user_limit: userLimit } : {}),
        ...(ref?.kind === kind ? { after } : {}),
        ...(acces.private ? acces : {}),
      })
      app.handleEvent({ type: 'channel.created', data: { server_id: serverId, channel: c, after: ref?.kind === kind ? after : '' } })
      channelCreate.fresh = c.id
      channelCreate.done = { serverId, channel: c }
      setTimeout(() => { if (channelCreate.fresh === c.id) channelCreate.fresh = '' }, 4000)
      router.go(hrefs.channel(serverId, c.id))
      onclose()
    } catch (e) {
      serverError = messageOf(e, '')
      if (!serverError) notify.error(e, 'Création impossible')
    } finally {
      busy = false
    }
  }
</script>

<Modal title="Créer un salon" onclose={fermer}>
  <form class="cc" onsubmit={(e) => { e.preventDefault(); void create() }}>
    {#if detail}<p class="v-note cc-in">dans {detail.server.name}</p>{/if}
    <div class="plbls-field">
      <label class="plbls-field__label" for="cc-name">Nom du salon</label>
      <span class="cc-name">
        <Icon name={acces.private ? 'lock' : icon} size={16} />
        <!-- svelte-ignore a11y_autofocus -->
        <input id="cc-name" class="plbls-input" bind:value={name} autofocus autocomplete="off" aria-invalid={touched && !!error} aria-describedby="cc-err" oninput={() => { touched = true; serverError = '' }} />
      </span>
      <p id="cc-err" class="cc-err" role="alert">{#if touched && error}<Icon name="alerte" size={14} />{error}{/if}</p>
      <span class="cc-apercu v-note">Aperçu :
        <span class="nav-item cc-preview" aria-label="Aperçu dans la barre latérale">
          <Icon name={acces.private ? 'lock' : icon} size={16} /><span class="v-ell">{name.trim() || 'nom-du-salon'}</span>
        </span>
      </span>
    </div>

    <div class="cc-cards" role="radiogroup" aria-label="Type de salon">
      {#each KINDS as k (k.kind)}
        <label class="cc-card" class:on={kind === k.kind}>
          <input type="radio" name="cc-kind" value={k.kind} bind:group={kind} onchange={() => (serverError = '')} />
          <span class="cc-card-h"><Icon name={k.icon} size={22} /><strong class="grow">{k.label}</strong><span class="cc-rad" aria-hidden="true"></span></span>
          <span class="v-note">{k.hint}</span>
        </label>
      {/each}
      <p class="v-note cc-aide">{choisi.hint}</p>
    </div>

    <SalonPrive {serverId} {acces} onchange={(a) => (acces = a)} />

    <details class="cc-adv">
      <summary class="v-lbl">Réglages avancés</summary>
      <div class="cc-adv-b">
        <div class="plbls-field">
          <label class="plbls-field__label" for="cc-topic">Sujet du salon</label>
          <input id="cc-topic" class="plbls-input" bind:value={topic} maxlength={MAX_TOPIC} />
        </div>
        {#if kind === 'text'}
          <div class="plbls-field">
            <span class="plbls-field__label">Mode lent</span>
            <Segments apparence="puces" label="Mode lent" bind:valeur={slowmode} options={SLOW.map(([label, valeur]) => ({ valeur, label }))} />
          </div>
        {:else if isVoiceKind(kind)}
          <div class="plbls-field">
            <span class="plbls-field__label">Limite de participants</span>
            <Segments apparence="puces" label="Limite de participants" bind:valeur={userLimit} options={[{ valeur: 0, label: `Aucune (${app.maximums.participants} au plus)` }, ...[2, 3, 4, 5, 6, 7, 8, 9].filter((n) => n < app.maximums.participants).map((n) => ({ valeur: n, label: `${n} participants` }))]} />
          </div>
        {/if}
      </div>
    </details>

    <div class="v-actions">
      <Bouton variante="contour" onclick={() => fermer()}>Annuler</Bouton>
      <Bouton type="submit" disabled={!valid || busy}>Créer le salon</Bouton>
    </div>
  </form>
</Modal>

<style>
  .cc { display: flex; flex-direction: column; gap: 16px; }
  .cc-in { margin: -8px 0 0; }
  .cc-cards { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px; }
  .cc-card { position: relative; display: flex; flex-direction: column; gap: 6px; padding: 14px; border-radius: var(--r); background: var(--surface); box-shadow: inset 0 0 0 1px var(--trait-fort); cursor: pointer; transition: background var(--d) var(--sortie), box-shadow var(--d) var(--sortie); }
  .cc-card:nth-last-child(2):nth-child(odd) { grid-column: 1 / -1; }
  .cc-card:hover { background: var(--papier-2); }
  .cc-card.on { background: var(--rose-doux); box-shadow: inset 0 0 0 2px var(--encre); }
  .cc-card input { position: absolute; opacity: 0; inset: 0; cursor: pointer; }
  .cc-card:has(input:focus-visible) { box-shadow: inset 0 0 0 2px var(--encre), var(--anneau); }
  .cc-card-h { display: flex; align-items: center; gap: 8px; }
  .cc-rad { width: 18px; height: 18px; border-radius: 50%; box-shadow: inset 0 0 0 1.5px var(--trait-fort); flex: none; }
  .cc-card.on .cc-rad { box-shadow: inset 0 0 0 5px var(--encre); background: var(--surface); }
  .cc-aide { display: none; }
  .cc-name { position: relative; display: flex; align-items: center; color: var(--gris); }
  .cc-name :global(svg) { position: absolute; left: 14px; pointer-events: none; }
  .cc-name input { flex: 1; min-width: 0; padding-left: 38px; }
  .cc-err { display: flex; align-items: center; gap: 6px; min-height: 1.2em; margin: 4px 0 0; color: var(--danger); font-size: 14px; }
  .cc-apercu { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .cc-preview { pointer-events: none; display: inline-flex; width: min(100%, 260px); height: 30px; background: var(--papier-2); }
  .cc-adv { box-shadow: 0 -1px 0 var(--trait); padding-top: 12px; }
  .cc-adv > summary { cursor: pointer; }
  .cc-adv > summary:focus-visible { outline: none; box-shadow: var(--anneau); border-radius: var(--r-xs); }
  .cc-adv-b { display: flex; flex-direction: column; gap: 12px; margin-top: 12px; }
  @media (max-width: 720px) {
    .cc-cards { grid-template-columns: repeat(auto-fit, minmax(56px, 1fr)); gap: 6px; }
    .cc-card, .cc-card:nth-last-child(2):nth-child(odd) { grid-column: auto; align-items: center; padding: 10px 2px; }
    .cc-card-h { flex-direction: column; gap: 4px; font-size: 12px; }
    .cc-card .v-note, .cc-rad { display: none; }
    .cc-aide { display: block; grid-column: 1 / -1; margin: 0; }
    :global(plbls-modal:has(.cc) .plbls-modal__fond) { padding: 0; }
    :global(plbls-modal:has(.cc) .plbls-modal) { display: flex; flex-direction: column; max-width: none; width: 100%; height: var(--vvh, 100dvh); max-height: none; border-radius: 0; }
    :global(plbls-modal:has(.cc) .plbls-modal__corps) { flex: 1 1 auto; min-height: 0; max-height: none; overflow-y: auto; overscroll-behavior: contain; -webkit-overflow-scrolling: touch; }
    .cc .v-actions { padding-bottom: calc(20px + env(safe-area-inset-bottom, 0px)); }
  }
</style>
