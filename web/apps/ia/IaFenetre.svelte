<script lang="ts">
  import type { Snippet } from 'svelte'
  import { Bouton, Modal } from '@plbls/ui-svelte'
  import { app } from '../estompe/lib/store.svelte'
  import { enregistrer, supprimer, type Element } from './actions'
  import IaEnvoi from './IaEnvoi.svelte'

  let { titre, p, detail, onreprendre, onclose, children, liens, boutons }: { titre: string; p: Element; detail: string; onreprendre: () => void; onclose: () => void; children: Snippet; liens?: Snippet; boutons?: Snippet } = $props()
  let envoi = $state(false)
</script>

{#if envoi}
  <IaEnvoi {p} {onclose} />
{:else}
  <Modal title={titre} {onclose}>
    <figure class="ia-grande">
      {@render children()}
      <figcaption><p>{p.titre}</p><span class="v-note">{detail}</span><span class="ia-grande-liens"><Bouton variante="lien" compact onclick={onreprendre}>Réutiliser la description</Bouton>{@render liens?.()}</span></figcaption>
    </figure>
    {#snippet pied()}
      <span class="ia-grande-gauche"><Bouton variante="discret" danger icone="corbeille" onclick={async () => { if (await supprimer(p)) onclose() }}>Supprimer</Bouton></span>
      {#if app.gens.length}<Bouton variante="contour" icone="envoi" onclick={() => (envoi = true)}>Envoyer à…</Bouton>{/if}
      {@render boutons?.()}
      <Bouton icone="telecharge" onclick={() => void enregistrer(p)}>Enregistrer</Bouton>
    {/snippet}
  </Modal>
{/if}

<style>
  :global(plbls-modal:has(.ia-grande) .plbls-modal) { max-width: 820px; }
  .ia-grande { margin: 0; display: flex; flex-direction: column; gap: 8px; }
  .ia-grande p { margin: 0; overflow-wrap: anywhere; }
  .ia-grande :global(:is(img, video)) { max-width: 100%; max-height: 54dvh; object-fit: contain; align-self: center; border-radius: var(--r-s); }
  .ia-grande-liens { display: flex; flex-wrap: wrap; gap: 0 16px; margin-top: 4px; }
  .ia-grande-gauche { margin-right: auto; }
</style>
