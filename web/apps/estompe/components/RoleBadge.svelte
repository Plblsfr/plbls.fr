<script lang="ts">
  let { kind }: { kind: 'bot' | 'owner' } = $props()
</script>

<span class="role-badge role-badge--{kind}" title={kind === 'bot' ? 'Compte automatique' : 'Propriétaire du serveur'}>{kind === 'bot' ? 'Bot' : 'Propriétaire'}</span>
