<script lang="ts">
  import { Alerte, Bouton, Interrupteur, Modal, Segments } from '@plbls/ui-svelte'
  import { api } from '../lib/api'
  import { blocages } from '../lib/blocages.svelte'
  import { apercuCitation } from '../lib/markdown'
  import { MOTIFS, signalement, type PersonneSignalee } from '../lib/signaler.svelte'
  import { messageOf, notify } from '../../../socle/lib/ui'

  let { personne, onclose }: { personne: PersonneSignalee; onclose: () => void } = $props()
  let motif = $state('')
  let precisions = $state('')
  let bloquer = $state(false)
  let erreur = $state('')
  let occupe = $state(false)

  async function envoyer(e: SubmitEvent) {
    e.preventDefault()
    occupe = true
    erreur = ''
    try {
      await api.sendReport(signalement(personne, motif, precisions))
      notify.ok('Signalement envoyé. Tu peux le suivre dans les paramètres.')
      onclose()
      if (bloquer) await blocages.bloquer(personne.id, personne.pseudo)
    } catch (err) {
      erreur = messageOf(err, 'Envoi impossible.')
    } finally {
      occupe = false
    }
  }
</script>

<Modal title={personne.message ? `Signaler un message de ${personne.pseudo}` : `Signaler ${personne.pseudo}`} {onclose}>
  <form class="sg" onsubmit={envoyer}>
    <p class="v-note">L’administrateur de Plbls reçoit ton signalement. La personne n’est pas prévenue.</p>
    {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
    {#if personne.message}<blockquote class="v-well sg-message">{apercuCitation(personne.message.content) || 'Message sans texte'}</blockquote>{/if}
    <div class="plbls-field">
      <span class="plbls-field__label">Motif</span>
      <Segments apparence="puces" label="Motif" bind:valeur={motif} options={MOTIFS.map((m) => ({ valeur: m, label: m }))} />
    </div>
    <div class="plbls-field">
      <label class="plbls-field__label" for="sg-precisions">Précisions (facultatif)</label>
      <textarea id="sg-precisions" class="plbls-input plbls-textarea" rows="3" maxlength="1000" bind:value={precisions}></textarea>
    </div>
    {#if !blocages.a(personne.id)}<Interrupteur bind:checked={bloquer}>Bloquer aussi {personne.pseudo}</Interrupteur>{/if}
    <div class="v-actions">
      <Bouton variante="contour" onclick={onclose}>Annuler</Bouton>
      <Bouton type="submit" {occupe} disabled={!motif}>Envoyer</Bouton>
    </div>
  </form>
</Modal>

<style>
  .sg { display: flex; flex-direction: column; gap: 14px; }
  .sg p { margin: 0; }
  .sg-message { max-height: 120px; margin: 0; padding: 10px 12px; overflow-y: auto; overflow-wrap: anywhere; font-size: 14px; }
  textarea { resize: vertical; }
</style>
