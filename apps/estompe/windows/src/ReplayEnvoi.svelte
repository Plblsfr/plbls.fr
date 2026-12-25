<script lang="ts">
  import { Modal, Alerte, Bouton } from '@plbls/ui-svelte'
  import { onDestroy } from 'svelte'
  import ChoixDestinataire from '../../../../web/estompe/src/components/ChoixDestinataire.svelte'
  import { ApiError } from '../../../../web/estompe/src/lib/api'
  import { conversationAvec, personnesProposees, salonsProposes } from '../../../../web/estompe/src/lib/destinataires'
  import { app } from '../../../../web/estompe/src/lib/store.svelte'
  import { messageOf, notify } from '../../../../web/estompe/src/lib/ui'
  import { decisionEnvoi, taille, type Clip } from './replay'
  import { envoyerClip, texteErreur, TropGros } from './replay.svelte'

  let { clip, onclose }: { clip: Clip; onclose: () => void } = $props()

  let choix = $state<string[]>([])
  let leger = $state(false)
  let occupe = $state(false)
  let erreur = $state('')
  let monte = true
  onDestroy(() => (monte = false))

  const mode = $derived(leger ? 'leger' : decisionEnvoi(clip, app.limits.video))
  const gens = $derived([...personnesProposees(), ...salonsProposes(['send_messages', 'attach_files'])])

  async function envoyer() {
    const cible = gens.find((d) => d.cle === choix[0])
    if (!cible || mode === 'refus' || occupe) return
    occupe = true
    erreur = ''
    try {
      await envoyerClip(clip, (await conversationAvec(cible)).key, mode)
      notify.ok(`Clip « ${clip.nom} » envoyé à ${cible.nom}.`)
      if (monte) onclose()
    } catch (e) {
      if (e instanceof TropGros && mode !== 'leger') leger = true
      else if (monte) erreur = e instanceof TropGros ? 'Le clip réencodé dépasse encore la limite d’envoi.' : e instanceof ApiError ? messageOf(e, 'Envoi impossible') : texteErreur(e)
      else notify.fail(`Envoi de « ${clip.nom} » impossible.`)
    } finally { occupe = false }
  }
</script>

<Modal title="Envoyer le clip" onclose={onclose}>
  <div class="re">
    <p class="v-note re-clip"><strong class="v-ell">{clip.nom}</strong> · {taille(clip.tailleOctets)}</p>
    {#if mode === 'refus'}
      <Alerte ton="danger" titre="Clip trop long pour être envoyé">Ce clip dépasse la limite d’envoi ({taille(app.limits.video)}) et, même réencodé, il ne tiendrait pas dedans avec une qualité lisible. Enregistre un clip plus court.</Alerte>
    {:else}
      {#if mode === 'leger'}
        <Alerte titre="Clip plus gros que la limite d’envoi ({taille(app.limits.video)})">Il peut être réencodé plus léger, en H.264, pour tenir dans la limite : la qualité de la copie envoyée baisse, le clip d’origine n’est pas modifié.</Alerte>
      {:else if mode === 'h264'}
        <p class="v-note">{clip.codec === 'h264' ? 'Les pistes du jeu et du micro sont réunies en une seule avant l’envoi.' : 'Le clip est converti en H.264 avant l’envoi, pour être lisible sur le web et sur Android.'} Le clip d’origine n’est pas modifié.</p>
      {/if}
      <ChoixDestinataire label="Envoyer à" placeholder="Une personne, un salon…" {gens} bind:choix desactive={occupe} vide="Personne ni salon où envoyer un fichier." introuvable="Personne ni salon à ce nom." />
      {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
      {#if occupe}<p class="v-note" role="status">{mode === 'direct' ? 'Envoi en cours…' : 'Conversion puis envoi en cours… Tu peux fermer cette fenêtre : l’envoi continue.'}</p>{/if}
    {/if}
    <div class="v-actions">
      <Bouton variante="contour" onclick={onclose}>{mode === 'refus' || occupe ? 'Fermer' : 'Annuler'}</Bouton>
      {#if mode !== 'refus'}<Bouton disabled={!choix.length || occupe} onclick={envoyer}>{mode === 'leger' ? 'Réencoder et envoyer' : 'Envoyer'}</Bouton>{/if}
    </div>
  </div>
</Modal>

<style>
  .re { display: flex; flex-direction: column; gap: 12px; min-width: 0; }
  .re-clip { display: flex; gap: 6px; margin: 0; }
  .re :global(.v-alert), .re p { margin: 0; }
</style>
