<script lang="ts">
  import { Alerte, Bouton, Modal, sansAccents } from '@plbls/ui-svelte'
  import { api, ApiError } from '../lib/api'
  import { personnesProposees, type Destinataire } from '../lib/destinataires'
  import { hrefs, router } from '../../../socle/lib/route.svelte'
  import { app } from '../lib/store.svelte'
  import type { DM } from '../lib/types'
  import { messageOf } from '../../../socle/lib/ui'
  import ChoixDestinataire from './ChoixDestinataire.svelte'

  let { onclose }: { onclose: () => void } = $props()

  let recherche = $state('')
  let error = $state('')
  let occupe = $state('')

  const gens = $derived(personnesProposees().map((d) => ({ ...d, groupe: undefined })))
  const saisi = $derived(recherche.trim().replace(/^@/, ''))
  const horsServeurs = $derived(/^[A-Za-z0-9_.-]{3,20}$/.test(saisi) && !gens.some((d) => sansAccents(d.pseudo ?? '') === sansAccents(saisi)))

  async function ouvrir(cle: string, trouver: () => Promise<DM>) {
    if (occupe) return
    occupe = cle
    error = ''
    try {
      const dm = await trouver()
      onclose()
      router.go(hrefs.dm(dm.id))
    } catch (err) {
      error = err instanceof ApiError && err.code === 'user_not_found' ? `Personne ne s’appelle « ${saisi} ».`
        : err instanceof ApiError && err.code === 'self_dm' ? 'Tu ne peux pas t’écrire à toi-même.'
        : messageOf(err)
    } finally {
      occupe = ''
    }
  }

  const ecrire = (d: Destinataire) => ouvrir(d.cle, () => app.ouvrirDm(d.personne!))
  const ecrireAuPseudo = () => ouvrir('pseudo', async () => {
    const dm = await api.openDM(saisi)
    app.addDm(dm)
    return dm
  })
</script>

<Modal title="Nouveau message privé" {onclose}>
  <form class="ndm" onsubmit={(e) => { e.preventDefault(); if (horsServeurs) void ecrireAuPseudo() }}>
    {#if error}<Alerte ton="danger">{error}</Alerte>{/if}
    <ChoixDestinataire id="dm-pseudo" label="À qui écrire ?" {gens} {occupe} autofocus bind:recherche vide="Personne dans tes serveurs pour l’instant. Écris un pseudo exact." onchoix={(d) => void ecrire(d)} />
    {#if horsServeurs}
      <div class="ndm-hors"><Bouton variante="contour" type="submit" disabled={!!occupe}>Écrire au pseudo « {saisi} »</Bouton></div>
    {/if}
  </form>
</Modal>

<style>
  .ndm { display: flex; flex-direction: column; gap: 12px; }
  .ndm-hors :global(.plbls-button) { min-height: 44px; }
</style>
