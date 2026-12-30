<script lang="ts">
  import { Alerte, Attente, Bouton, Modal } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { api } from '../lib/api'
  import { lienPublic } from '../../../socle/lib/config'
  import { Lecture } from '../../../socle/lib/lecture.svelte'
  import { hrefs } from '../../../socle/lib/route.svelte'
  import { copier } from '../lib/serveurs'
  import { app } from '../lib/store.svelte'
  import { notify } from '../../../socle/lib/ui'

  let { sid, onclose }: { sid: string; onclose: () => void } = $props()

  const lecture = new Lecture(async () => {
    const mien = (await api.serverInvites(sid)).find((i) => !i.max_uses && !i.expires_at && i.created_by === app.pseudo)
    return mien ?? (await api.createServerInvite(sid))
  }, 'Le lien d’invitation n’a pas pu être créé.')
  onMount(() => void lecture.lire())
  const lien = $derived(lecture.data ? lienPublic(hrefs.join(lecture.data.code)) : '')

  async function copie() {
    if (await copier(Promise.resolve(lien))) {
      notify.ok('Lien copié')
      onclose()
    } else notify.fail('La copie a échoué : sélectionne le lien et copie-le.')
  }
</script>

<Modal title="Invite tes amis" {onclose}>
  <div class="inv">
    <p class="v-note">Envoie ce lien à qui tu veux voir arriver sur « {app.details[sid]?.server.name ?? app.servers.find((s) => s.id === sid)?.name} ».</p>
    {#if lien}
      <input class="plbls-input v-mono" readonly value={lien} aria-label="Lien d’invitation" onfocus={(e) => e.currentTarget.select()} />
      {#if lecture.data?.opens_access}<Alerte ton="attention">Ce lien ouvre aussi Plbls à la personne qui l’utilise : envoie-le seulement à quelqu’un que tu connais.</Alerte>{/if}
    {:else}
      <Attente texte="Préparation du lien…" erreur={lecture.erreur} reessayer={lecture.lire} />
    {/if}
    <div class="v-actions">
      <Bouton variante="contour" onclick={onclose}>Plus tard</Bouton>
      <Bouton icone="copie" disabled={!lien} onclick={copie}>Copier le lien</Bouton>
    </div>
  </div>
</Modal>

<style>
  .inv { display: flex; flex-direction: column; gap: 14px; }
  .inv p { margin: 0; }
</style>
