<script lang="ts">
  import { Alerte, Bouton } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import ChoixDestinataire from '../../components/ChoixDestinataire.svelte'
  import { envoyerA, personnesProposees, salonsProposes } from '../../lib/destinataires'
  import { router } from '../../lib/route.svelte'
  import { notify } from '../../lib/ui'
  import type { Voyage } from './api'
  import CarteVoyage from './CarteVoyage.svelte'
  import { contenuPartage } from './lien'
  import { voyages } from './voyages.svelte'

  let { voyage }: { voyage: Voyage } = $props()

  const brouillon = voyages.brouillons[untrack(() => voyage.id)] ?? { choix: [], message: '' }
  let choix = $state<string[]>([...brouillon.choix])
  let message = $state(brouillon.message)
  $effect(() => { voyages.brouillons[voyage.id] = { choix: [...choix], message } })
  let envoi = $state(false)
  let envoye = $state.raw<{ nom: string; href: string } | null>(null)

  const gens = $derived([...personnesProposees(), ...salonsProposes()])
  const calcul = $derived(voyage.calcul)

  async function envoyer(e: SubmitEvent) {
    e.preventDefault()
    const c = gens.find((x) => x.cle === choix[0])
    if (!c || !calcul || envoi) return
    envoi = true
    envoye = null
    try {
      envoye = { nom: c.nom, href: await envoyerA(c, contenuPartage({ id: voyage.id, titre: voyage.titre, jours: calcul.jours.length, distance_m: calcul.totaux.distance_m }, message)) }
      choix = []
      message = ''
    } catch (err) {
      notify.error(err, 'Le voyage n’a pas pu être envoyé')
    } finally {
      envoi = false
    }
  }
</script>

{#if !calcul}
  <p class="v-note">Calcule l’itinéraire avant de le partager : la carte affiche les étapes, la distance et les coûts.</p>
{:else}
  <div class="voy-envoi">
    <form class="voy-envoi-form" onsubmit={envoyer}>
      {#if envoye}
        <Alerte ton="ok">Voyage envoyé à {envoye.nom}.{#snippet action()}<Bouton variante="lien" compact onclick={() => router.go(envoye!.href)}>Voir la conversation</Bouton>{/snippet}</Alerte>
      {/if}
      <p class="v-note">La personne voit le voyage sans pouvoir le changer, tel qu’il est au moment où elle l’ouvre.</p>
      <ChoixDestinataire label="Envoyer à" placeholder="Une personne, un salon…" maxlength={60} {gens} bind:choix introuvable="Personne ni salon à ce nom." />
      <label class="voy-champ">Message<input class="plbls-input" maxlength="500" placeholder="Voilà le plan pour samedi" bind:value={message} /></label>
      <div class="v-actions"><Bouton type="submit" disabled={!choix.length || envoi}>{envoi ? 'Envoi…' : 'Envoyer'}</Bouton></div>
    </form>
    <div class="voy-envoi-apercu">
      <span class="voy-lab">Aperçu</span>
      <CarteVoyage {voyage} />
    </div>
  </div>
{/if}
