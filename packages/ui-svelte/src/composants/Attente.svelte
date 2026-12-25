<script lang="ts">
  import { tick, type Snippet } from 'svelte'
  import Alerte from './Alerte.svelte'
  import Bouton from './Bouton.svelte'
  import Icon from './Icon.svelte'
  import Loader from './Loader.svelte'
  import { DELAI_RELANCE, relancer } from '../lib/relance'

  type Props = {
    reessayer: () => unknown
    erreur?: string | boolean | null
    texte?: string
    titre?: string
    class?: string
    children?: Snippet
    action?: Snippet
  }

  let { reessayer, erreur = null, texte = 'Chargement…', titre, class: classe = '', children, action: autre }: Props = $props()

  let lent = $state(false)
  let tour = $state(0)
  let essais = $state(0)
  let occupe = $state(false)
  let derniere = $state<string | boolean | null>(null)
  $effect.pre(() => {
    if (erreur) derniere = erreur
    else if (!essais) derniere = null
  })

  const enPanne = $derived(!!erreur || (essais > 0 && !!derniere))
  const affichee = $derived(erreur || derniere)
  const message = $derived(typeof affichee === 'string' ? affichee : titre ? 'Le reste de Plbls marche. Tout revient ici dès que ça répond.' : 'Impossible de lire cette liste pour le moment.')

  async function essayer() {
    essais++
    await Promise.resolve().then(() => reessayer()).catch(() => {})
    await tick()
    essais--
  }
  async function auClic() {
    tour++
    occupe = true
    await essayer()
    occupe = false
  }

  $effect(() => {
    if (enPanne) return
    void tour
    const t = setTimeout(() => (lent = true), DELAI_RELANCE)
    return () => {
      clearTimeout(t)
      lent = false
    }
  })
  $effect(() => { if (enPanne) return relancer(essayer) })
</script>

{#if titre}
  <section class="attente attente-page {classe}">
    {#if enPanne}
      <span class="attente-rond" aria-hidden="true"><Icon name="alerte" size={24} /></span>
      <div class="attente-dit" role="alert"><h2>{titre}</h2><p>{message}</p></div>
      <div class="attente-boutons"><Bouton icone="actualise" {occupe} onclick={auClic}>Réessayer</Bouton>{@render autre?.()}</div>
    {:else}
      {#if children}{@render children()}{:else}<Loader size="lg" text={texte} />{/if}
      {#if lent}
        <p role="status">C’est plus long que d’habitude.</p>
        <Bouton variante="contour" icone="actualise" onclick={auClic}>Réessayer</Bouton>
      {/if}
    {/if}
  </section>
{:else if enPanne}
  <Alerte ton="danger" class="attente-alerte {classe}">
    {message}
    {#snippet action()}<span class="attente-boutons"><Bouton variante="contour" compact {occupe} onclick={auClic}>Réessayer</Bouton>{@render autre?.()}</span>{/snippet}
  </Alerte>
{:else}
  <div class="attente attente-ligne {classe}">
    {#if children}{@render children()}{:else}<Loader size="sm" text={texte} />{/if}
    {#if lent}<p class="attente-lent"><span role="status">C’est plus long que d’habitude.</span> <Bouton variante="contour" compact onclick={auClic}>Réessayer</Bouton></p>{/if}
  </div>
{/if}

<style>
  .attente { display: flex; align-items: center; }
  .attente p { margin: 0; font-size: 14px; line-height: 1.5; color: var(--gris); }
  .attente-page { flex: 1 1 auto; flex-direction: column; justify-content: center; gap: 16px; width: 100%; min-height: min(320px, 60vh); padding: 32px 16px; text-align: center; }
  .attente-page :global(.loader-text) { font-size: 14px; }
  .attente-rond { display: grid; place-items: center; width: 56px; height: 56px; border-radius: 50%; background: var(--danger-fond); color: var(--danger); }
  .attente-dit { display: flex; flex-direction: column; gap: 6px; max-width: 400px; }
  .attente-dit h2 { margin: 0; font: 700 22px/1.2 var(--f-titre); letter-spacing: -0.02em; text-wrap: balance; }
  .attente .attente-dit p { font-size: 15px; color: var(--encre-2); text-wrap: pretty; }
  .attente-boutons { display: flex; flex-wrap: wrap; align-items: center; justify-content: center; gap: 8px; }
  .attente-ligne { flex-direction: column; gap: 12px; padding: 24px 16px; }
  .attente-lent { display: flex; flex-wrap: wrap; align-items: center; justify-content: center; gap: 4px 12px; }
</style>
