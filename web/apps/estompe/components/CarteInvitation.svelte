<script lang="ts">
  import { api } from '../lib/api'
  import { phraseInvitation } from '../lib/arrivee'
  import { initials } from '../../../socle/lib/format'
  import type { LienInvitation } from '../lib/types'

  let { code, lien }: { code: string; lien: LienInvitation } = $props()
  let cassee = $state(false)
</script>

<div class="invitation">
  <span class="plbls-avatar sv-icon sv-icon--lg" aria-hidden="true">
    {#if lien.icon_version && !cassee}<img class="av-img" src={api.inviteIcon(code, lien.icon_version)} alt="" onerror={() => (cassee = true)} />{:else}{initials(lien.name)}{/if}
  </span>
  <div class="invitation-texte">
    <b>{lien.name}</b>
    <span class="v-note">{phraseInvitation(lien)}</span>
  </div>
</div>

<style>
  .invitation { display: flex; align-items: center; gap: 14px; min-width: 0; }
  .invitation-texte { display: flex; flex-direction: column; gap: 2px; min-width: 0; overflow-wrap: anywhere; }
  .invitation-texte b { font-family: var(--f-titre); font-size: 20px; font-weight: 700; letter-spacing: -0.02em; line-height: 1.15; }
</style>
