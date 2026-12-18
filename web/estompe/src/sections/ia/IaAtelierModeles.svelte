<script lang="ts">
  import { Bouton, ChampRecherche, EtatVide, Icon, Modal } from '@plbls/ui-svelte'
  import type { GroupeModeles } from './atelier'

  let { groupes, valeur, sondage, onchoisir, onactualiser, onclose }: { groupes: GroupeModeles[]; valeur: string; sondage: boolean; onchoisir: (valeur: string) => void; onactualiser: () => void; onclose: () => void } = $props()
  let recherche = $state('')

  const filtres = $derived.by(() => {
    const q = recherche.trim().toLowerCase()
    const tous = [{ groupe: '', options: [{ valeur: '', label: 'Modèle par défaut de Pi' }] }, ...groupes]
    return q ? tous.map((g) => ({ ...g, options: g.options.filter((o) => `${g.groupe} ${o.label} ${o.valeur}`.toLowerCase().includes(q)) })).filter((g) => g.options.length) : tous
  })

  function choisir(v: string) {
    onchoisir(v)
    onclose()
  }
</script>

<Modal title="Modèle" {onclose}>
  <div class="am-corps">
    <ChampRecherche bind:valeur={recherche} label="Chercher un modèle" autofocus />
    <div class="am-liste">
      {#each filtres as g (g.groupe)}
        <div class="am-groupe">
          {#if g.groupe}<span class="am-titre">{g.groupe}</span>{/if}
          {#each g.options as o (o.valeur)}
            <button class="am-option" class:on={o.valeur === valeur} aria-pressed={o.valeur === valeur} onclick={() => choisir(o.valeur)}>
              <span class="v-ell">{o.label}</span>
              {#if o.valeur === valeur}<Icon name="ok" size={15} />{/if}
            </button>
          {/each}
        </div>
      {:else}
        <EtatVide discret>Aucun modèle ne correspond.</EtatVide>
      {/each}
    </div>
  </div>
  {#snippet pied()}
    <span class="v-note grow">Modèles locaux : page Modèles. En ligne : clés dans les réglages de l’Atelier.</span>
    <Bouton variante="discret" compact icone="actualise" occupe={sondage} onclick={onactualiser}>Actualiser</Bouton>
  {/snippet}
</Modal>

<style>
  .am-corps { display: flex; flex-direction: column; gap: 10px; }
  .am-liste { max-height: min(55vh, 520px); overflow-y: auto; display: flex; flex-direction: column; gap: 10px; }
  .am-groupe { display: flex; flex-direction: column; gap: 1px; }
  .am-titre { padding: 4px 10px; font-size: 12px; font-weight: 600; color: var(--gris); }
  .am-option { display: flex; align-items: center; justify-content: space-between; gap: 8px; width: 100%; padding: 8px 10px; border: 0; border-radius: var(--r-s); background: transparent; color: var(--encre); font: inherit; text-align: left; cursor: pointer; }
  .am-option:hover { background: var(--papier-2); }
  .am-option.on { background: var(--rose-doux); }
  .am-option:focus-visible { outline: none; box-shadow: var(--anneau); }
</style>
