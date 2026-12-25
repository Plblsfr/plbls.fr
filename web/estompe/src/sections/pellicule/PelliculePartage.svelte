<script lang="ts">
  import { BoutonIcone, Bouton, Modal } from '@plbls/ui-svelte'
  import { notify } from '../../lib/ui'
  import { message, pelliculeApi, type Album, type Partage } from './api'

  let { album, partages, onchange, onclose }: { album: Album; partages: Partage[]; onchange: (p: Partage[]) => void; onclose: () => void } = $props()

  let email = $state('')
  let role = $state<'read' | 'add'>('read')
  let envoi = $state(false)

  async function partager(e: SubmitEvent) {
    e.preventDefault()
    const adresse = email.trim()
    if (!adresse) return
    envoi = true
    try {
      const p = await pelliculeApi.partager(album.id, adresse, role)
      onchange([...partages.filter((x) => x.id !== p.id && x.email !== p.email), p])
      email = ''
    } catch (err) { notify.fail(message(err, 'Le partage a échoué.')) } finally { envoi = false }
  }

  async function retirer(p: Partage) {
    try {
      await pelliculeApi.retirerPartage(album.id, p.id)
      onchange(partages.filter((x) => x.id !== p.id))
      notify.annulable(`${p.email} ne voit plus cet album.`, async () => {
        const n = await pelliculeApi.partager(album.id, p.email, p.role)
        onchange([...partages.filter((x) => x.id !== n.id), n])
      })
    } catch (err) { notify.fail(message(err, 'Impossible de retirer ce partage.')) }
  }
</script>

<Modal title={`Partager « ${album.name} »`} {onclose}>
  <form onsubmit={partager}>
    <p class="v-note">La personne retrouve l’album dans « Partagés avec moi ». Avec « Ajout de photos », elle peut aussi y mettre les siennes.</p>
    <div class="pel-ligne-form">
      <input class="plbls-input grow" type="email" autocomplete="email" placeholder="adresse@exemple.fr" aria-label="Adresse e-mail" bind:value={email} />
      <select class="plbls-select" aria-label="Droit" bind:value={role}>
        <option value="read">Lecture</option>
        <option value="add">Ajout de photos</option>
      </select>
      <Bouton type="submit" icone="plus" disabled={!email.trim()} occupe={envoi}>Partager</Bouton>
    </div>
  </form>
  {#if partages.length}
    <ul class="pel-partages" aria-label="Personnes ayant accès">
      {#each partages as p (p.id)}
        <li><span class="grow v-ell">{p.email}</span><small>{p.role === 'add' ? 'Ajout de photos' : 'Lecture'}</small><BoutonIcone icone="x" label={`Retirer le partage avec ${p.email}`} tailleIcone={16} onclick={() => retirer(p)} /></li>
      {/each}
    </ul>
  {:else}<p class="v-note">Cet album n’est partagé avec personne.</p>{/if}
  {#snippet pied()}<Bouton variante="contour" onclick={onclose}>Fermer</Bouton>{/snippet}
</Modal>
