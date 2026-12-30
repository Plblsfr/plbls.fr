<script lang="ts">
  import { Alerte, Attente, Bouton, Modal } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import { router } from '../../socle/lib/route.svelte'
  import { hrefVoyages } from './adresses'
  import { notify } from '../../socle/lib/ui'
  import { messagerie } from '../../socle/messagerie'
  import type { Voyage } from './api'
  import CarteVoyage from './CarteVoyage.svelte'
  import { manques, versEntree } from './etapes'
  import { contenuPartage } from './lien'
  import { voyages } from './voyages.svelte'

  let { voyage, onclose }: { voyage: Voyage; onclose: () => void } = $props()

  const m = messagerie()
  const brouillon = voyages.brouillons[untrack(() => voyage.id)] ?? { choix: [], message: '' }
  let choix = $state<string[]>([...brouillon.choix])
  let message = $state(brouillon.message)
  $effect(() => { voyages.brouillons[voyage.id] = { choix: [...choix], message } })
  let envoi = $state(false)
  let envoye = $state.raw<{ nom: string; href: string } | null>(null)

  const gens = $derived([...(m?.personnes() ?? []), ...(m?.salons() ?? [])])
  const calcul = $derived(voyage.calcul ?? (voyages.ouvert?.id === voyage.id ? voyages.ouvert.calcul : null))
  const aFaire = $derived(manques(voyage.etapes.map(versEntree)))
  let demande = $state(false)

  function completer() {
    const adresse = hrefVoyages('v', voyage.id)
    onclose()
    router.go(adresse)
  }

  async function calculer() {
    demande = true
    try {
      if (voyages.ouvert?.id !== voyage.id) await voyages.ouvrir(voyage.id)
      await voyages.calculer()
    } catch (e) {
      notify.error(e, 'L’itinéraire n’a pas pu être calculé')
    } finally {
      demande = false
    }
  }

  async function envoyer(e: SubmitEvent) {
    e.preventDefault()
    const c = gens.find((x) => x.cle === choix[0])
    if (!m || !c || !calcul || envoi) return
    envoi = true
    envoye = null
    try {
      envoye = { nom: c.nom, href: await m.envoyer(c, contenuPartage({ id: voyage.id, titre: voyage.titre, jours: calcul.jours.length, distance_m: calcul.totaux.distance_m }, message)) }
      choix = []
      message = ''
    } catch (err) {
      notify.error(err, 'Le voyage n’a pas pu être envoyé')
    } finally {
      envoi = false
    }
  }
</script>

<Modal title="Partager dans un message" wide={!!calcul} {onclose}>
  {#if !calcul}
    {#if demande}
      <Attente texte="Calcul de l’itinéraire…" reessayer={calculer} />
    {:else if aFaire.length}
      <div class="voy-envoi-form">
        <p class="v-note">Il manque quelque chose à ce voyage avant de le partager.</p>
        <ul class="voy-manques">{#each aFaire as manque (manque)}<li>{manque}</li>{/each}</ul>
        <div class="v-actions"><Bouton onclick={completer}>Compléter le voyage</Bouton></div>
      </div>
    {:else}
      <div class="voy-envoi-form">
        {#if voyages.ouvert?.id === voyage.id && voyages.erreurCalcul}<Alerte ton="danger">{voyages.erreurCalcul}</Alerte>{/if}
        <p class="v-note">La personne verra les étapes, la distance et les coûts : il faut d’abord calculer l’itinéraire.</p>
        <div class="v-actions"><Bouton onclick={() => void calculer()}>Calculer l’itinéraire</Bouton></div>
      </div>
    {/if}
  {:else}
    <div class="voy-envoi">
      <form class="voy-envoi-form" onsubmit={envoyer}>
        {#if envoye}
          <Alerte ton="ok">Voyage envoyé à {envoye.nom}.{#snippet action()}<Bouton variante="lien" compact onclick={() => router.go(envoye!.href)}>Voir la conversation</Bouton>{/snippet}</Alerte>
        {/if}
        <p class="v-note">La personne voit le voyage sans pouvoir le changer, tel qu’il est au moment où elle l’ouvre.</p>
        {#if m}<m.ChoixDestinataire label="Envoyer à" placeholder="Une personne, un salon…" maxlength={60} {gens} bind:choix introuvable="Personne ni salon à ce nom." />{/if}
        <label class="voy-champ">Message<input class="plbls-input" maxlength="500" placeholder="Voilà le plan pour samedi" bind:value={message} /></label>
        <div class="v-actions"><Bouton type="submit" disabled={!choix.length || envoi}>{envoi ? 'Envoi…' : 'Envoyer'}</Bouton></div>
      </form>
      <div class="voy-envoi-apercu">
        <span class="voy-lab">Aperçu</span>
        <CarteVoyage voyage={{ ...voyage, calcul }} />
      </div>
    </div>
  {/if}
</Modal>
