<script lang="ts">
  import { Bouton, Interrupteur } from '@plbls/ui-svelte'
  import { app } from '../../lib/store.svelte'
  import { notify } from '../../../../socle/lib/ui'
  import { isVoiceKind, type NotifyLevel } from '../../lib/types'
  import { reglerNiveau } from '../../lib/notifs'

  let { sid, nom }: { sid: string; nom: string } = $props()

  const channels = $derived(app.details[sid]?.channels.filter((c) => !isVoiceKind(c.kind)) ?? [])
  const ns = $derived(app.notifySettings)
  let ajoutes = $state<string[]>([])
  const regles = $derived(channels.filter((c) => ns.levels[c.id] || ajoutes.includes(c.id)))
  const autres = $derived(channels.filter((c) => !regles.includes(c)))
  const ignore = (coche: boolean) => app.saveNotifySettings({ ignore_group: coche ? [...new Set([...(ns.ignore_group ?? []), sid])] : (ns.ignore_group ?? []).filter((i) => i !== sid) }).catch((e) => notify.error(e, 'Ce réglage n’a pas pu être enregistré'))
  function retirer(id: string) {
    ajoutes = ajoutes.filter((a) => a !== id)
    void reglerNiveau(id, '')
  }
</script>

{#snippet niveau(id: string, label: string, unset: string)}
  <div class="p-ligne">
    <label class="p-grow" for={'nl-' + id}>{label}</label>
    <select id={'nl-' + id} class="plbls-select" disabled={!app.notifyLus} value={ns.levels[id] ?? ''} onchange={(e) => void reglerNiveau(id, e.currentTarget.value as NotifyLevel | '')}>
      <option value="">{unset}</option>
      <option value="all">Tous les messages</option>
      <option value="mentions">Mentions seulement</option>
      <option value="none">Rien</option>
    </select>
  </div>
{/snippet}

{@render niveau(sid, `Tout le serveur ${nom}`, 'Mentions (par défaut)')}
<Interrupteur checked={(ns.ignore_group ?? []).includes(sid)} disabled={!app.notifyLus} onchange={ignore}>Ne pas me prévenir quand on écrit à tout le monde</Interrupteur>
<details class="notif-salons" open={regles.length > 0}>
  <summary>Salons{regles.length ? ` (${regles.length} à part)` : ''}</summary>
  <div class="notif-liste">
    {#each regles as ch (ch.id)}
      <div class="notif-salon">
        {@render niveau(ch.id, `#${ch.name}`, 'Comme le serveur')}
        <Bouton variante="discret" compact disabled={!app.notifyLus} onclick={() => retirer(ch.id)}>Retirer</Bouton>
      </div>
    {/each}
    {#if autres.length}
      <div class="p-ligne">
        <label class="p-grow" for="nl-add">Régler un autre salon</label>
        <select id="nl-add" class="plbls-select" disabled={!app.notifyLus} value="" onchange={(e) => { ajoutes = [...ajoutes, e.currentTarget.value]; e.currentTarget.value = '' }}>
          <option value="">Choisir un salon…</option>
          {#each autres as ch (ch.id)}<option value={ch.id}>#{ch.name}</option>{/each}
        </select>
      </div>
    {/if}
  </div>
</details>

<style>
  .notif-salons summary { display: flex; align-items: center; min-height: max(32px, var(--cible)); cursor: pointer; font-size: 14px; font-weight: 600; color: var(--encre-2); border-radius: var(--r-xs); }
  .notif-salons summary { gap: 8px; }
  .notif-salons summary::before { content: '›'; font-size: 18px; transition: transform 0.15s; }
  .notif-salons[open] summary::before { transform: rotate(90deg); }
  .notif-salons summary:focus-visible { outline: none; box-shadow: var(--anneau); }
  .notif-liste { display: flex; flex-direction: column; gap: 4px; margin-top: 8px; }
  .notif-salon { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 8px; }
  .notif-salon > :global(.p-ligne) { flex: 1 1 240px; padding: 8px 0; }
</style>
