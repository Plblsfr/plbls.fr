<script lang="ts">
  import { Icon, Interrupteur } from '@plbls/ui-svelte'
  import { membresProposes } from '../lib/destinataires'
  import { app } from '../lib/store.svelte'
  import type { Acces } from '../lib/types'
  import ChoixDestinataire from './ChoixDestinataire.svelte'

  let { serverId, acces, onchange }: { serverId: string; acces: Acces; onchange: (a: Acces) => void } = $props()

  const roles = $derived((app.details[serverId]?.roles ?? []).filter((r) => !r.is_default))
  const gens = $derived(membresProposes(serverId, (m) => m.id !== app.meId))
  const basculer = (id: string) => onchange({ ...acces, roles: acces.roles.includes(id) ? acces.roles.filter((x) => x !== id) : [...acces.roles, id] })
  const choisis = () => acces.members.filter((id) => id !== app.meId)
  function membres(liste: string[]) {
    onchange({ ...acces, members: [...acces.members.filter((id) => id === app.meId), ...liste] })
  }
</script>

<div class="sp">
  <Interrupteur checked={acces.private} onchange={(coche) => onchange({ ...acces, private: coche })}><b>Salon privé</b> <span class="v-note">: visible seulement par les rôles et membres choisis</span></Interrupteur>
  {#if acces.private}
    <fieldset class="sp-pick">
      <legend class="v-lbl">Rôles ayant accès</legend>
      <div class="chips">
        {#each roles as r (r.id)}
          <button type="button" class="v-chip" class:line={!acces.roles.includes(r.id)} aria-pressed={acces.roles.includes(r.id)} onclick={() => basculer(r.id)}>{#if acces.roles.includes(r.id)}<Icon name="ok" size={14} />{/if}<span class="v-ell">{r.name}</span></button>
        {:else}<span class="v-note">Aucun rôle sur ce serveur.</span>{/each}
      </div>
    </fieldset>
    <fieldset class="sp-pick">
      <legend class="v-lbl">Membres ayant accès (tu y as toujours accès)</legend>
      <ChoixDestinataire label="Membres ayant accès" {gens} multiple bind:choix={choisis, membres} vide="Aucun autre membre." introuvable="Personne de ce nom sur ce serveur." />
    </fieldset>
  {/if}
</div>

<style>
  .sp { display: flex; flex-direction: column; gap: 12px; }
  .sp-pick { display: flex; flex-direction: column; gap: 8px; margin: 0; padding: 0 0 0 54px; border: 0; min-width: 0; }
  .sp-pick legend { padding: 0; margin-bottom: 6px; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; max-height: 168px; overflow-y: auto; }
  .chips .v-chip { max-width: 100%; min-height: max(28px, var(--cible)); }
  @media (max-width: 720px) { .sp-pick { padding-left: 0; } }
</style>
