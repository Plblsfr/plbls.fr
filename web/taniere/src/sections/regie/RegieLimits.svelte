<script lang="ts">
  import { Modal, Bouton, Interrupteur } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import { notify } from '$plbls/lib/ui'
  import { connexionTexte, limitBytes, limitInput, regieApi, type GlobalTransfer } from './regie'

  let { transfer, onclose }: { transfer: GlobalTransfer; onclose: () => void } = $props()

  const initial = untrack(() => transfer)
  let download = $state(limitInput(initial.download_limit))
  let upload = $state(limitInput(initial.upload_limit))
  let alternative = $state(initial.alternative)
  let busy = $state(false)
  const d = $derived(limitBytes(download))
  const u = $derived(limitBytes(upload))

  async function save(e: SubmitEvent) {
    e.preventDefault()
    if (d === null || u === null) return
    busy = true
    try { await regieApi.setTransfer(d, u, alternative); notify.ok('Limites enregistrées.'); onclose() } catch (err) { notify.error(err, 'Les limites n’ont pas pu être enregistrées') } finally { busy = false }
  }
</script>

<Modal title="Limites de débit" {onclose}>
  <p class="v-note">Connexion {connexionTexte(transfer.connection)}{transfer.peers !== undefined ? ` · ${transfer.peers} pairs` : ''}</p>
  <form class="rg-form" onsubmit={save}>
    <p class="v-note">Limites globales de qBittorrent, en Ko/s. Vide : sans limite.{transfer.alternative ? ' Les valeurs affichées sont celles du mode alternatif, actif.' : ''}</p>
    <label class="plbls-field"><span>Réception (Ko/s)</span><input class="plbls-input" inputmode="decimal" aria-invalid={d === null} bind:value={download} /></label>
    <label class="plbls-field"><span>Envoi (Ko/s)</span><input class="plbls-input" inputmode="decimal" aria-invalid={u === null} bind:value={upload} /></label>
    <Interrupteur bind:checked={alternative}>Mode alternatif (limites réduites réglées dans qBittorrent)</Interrupteur>
    <div class="v-actions">
      <Bouton variante="contour" onclick={onclose}>Annuler</Bouton>
      <Bouton type="submit" disabled={busy || d === null || u === null}>Enregistrer</Bouton>
    </div>
  </form>
</Modal>

<style>
  .rg-form { display: flex; flex-direction: column; gap: var(--espace-3); }
  .rg-form .v-note { margin: 0; }
</style>
