<script lang="ts">
  import { Attente, Modal } from '@plbls/ui-svelte'
  import { api } from '../lib/api'
  import { lienPublic } from '../lib/config'
  import { Lecture } from '../lib/lecture.svelte'
  import { hrefs } from '../lib/route.svelte'
  import { creerLienInvitation, lienOuvert } from '../lib/serveurs'

  let { serverId, nom, onclose }: { serverId: string; nom: string; onclose: () => void } = $props()

  const lien = new Lecture(async () => {
    const deja = lienOuvert(await api.serverInvites(serverId))
    return deja ? lienPublic(hrefs.join(deja.code)) : creerLienInvitation(serverId)
  }, 'Impossible de préparer le lien pour le moment.')
  $effect(() => void lien.lire())
</script>

<Modal title="Inviter dans {nom}" {onclose}>
  <div class="inviter">
    <p>Envoie ce lien à qui tu veux : la personne arrive dans le serveur, puis te rejoint dans le salon.</p>
    {#if lien.data}
      <plbls-copy-field label="Lien d'invitation" value={lien.data}></plbls-copy-field>
      <p class="v-note">Le lien reste valable jusqu'à ce que quelqu'un le supprime dans les paramètres du serveur.</p>
    {:else}
      <Attente texte="Préparation du lien…" erreur={lien.erreur} reessayer={lien.lire} />
    {/if}
  </div>
</Modal>

<style>
  .inviter { display: grid; gap: 12px; min-width: min(420px, 80vw); }
  .inviter p { margin: 0; }
</style>
