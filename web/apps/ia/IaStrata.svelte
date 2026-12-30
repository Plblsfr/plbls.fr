<script lang="ts">
  import { Bouton, Etiquette } from '@plbls/ui-svelte'
  import { taille } from './ia'
  import { ia } from './ia.svelte'

  let { tenter }: { tenter: (f: () => Promise<unknown>) => Promise<void> } = $props()
  const prepare = $derived(ia.journalStrata?.id || null)
  let actualise = $state(false)

  async function actualiser() {
    actualise = true
    await tenter(() => ia.actualiserStrata())
    actualise = false
  }

  $effect(() => {
    if (!ia.strata.length) void tenter(() => ia.chargerStrata())
  })
</script>

<section>
  <div class="ia-titre"><h2 class="side-title">Strata (expérimental)</h2><Bouton variante="discret" compact icone="actualise" disabled={actualise} onclick={actualiser}>Actualiser</Bouton></div>
  <ul class="ia-liste">
    {#each ia.strata as m (m.id)}
      <li>
        <div class="grow ia-infos"><strong>{m.nom}</strong><span class="v-note">{taille(m.taille)} · pour une {m.memoire}</span></div>
        {#if m.actif}<Etiquette ton="ok">Chargé</Etiquette><Bouton variante="contour" compact onclick={() => tenter(() => ia.arreterStrata())}>Arrêter</Bouton>
        {:else if prepare === m.id}<Bouton variante="contour" compact onclick={() => ia.annuler(m.id)}>Annuler</Bouton>
        {:else if !prepare}<Bouton variante="contour" compact icone={m.prepare ? undefined : 'telecharge'} onclick={() => tenter(() => ia.preparerStrata(m.id))}>{m.prepare ? 'Charger' : 'Préparer'}</Bouton>{/if}
      </li>
    {/each}
  </ul>
  {#if ia.journalStrata}
    <p class="v-note" role="status">{ia.journalStrata.id ? 'Préparation en cours…' : 'La préparation s’est arrêtée.'}</p>
    <details class="ia-technique"><summary>Détails techniques</summary><pre class="ia-journal">{ia.journalStrata.lignes.slice(-12).join('\n') || 'Démarrage de Strata…'}</pre></details>
  {/if}
  <p class="v-note">Pour les très gros modèles : la carte graphique et le processeur se partagent le travail. « Préparer » télécharge le moteur puis le modèle, plus de 10 Go. Un modèle préparé apparaît ensuite dans le choix de l’IA des discussions.</p>
</section>

<style>
  section { display: flex; flex-direction: column; gap: var(--espace-2); }
  .ia-titre { display: flex; align-items: center; gap: 8px; justify-content: space-between; min-width: 0; }
  .ia-liste { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .ia-liste li { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; padding: 8px 4px; border-bottom: 1px solid var(--trait); min-width: 0; }
  .ia-infos { flex-basis: 200px; display: flex; flex-direction: column; min-width: 0; }
  .ia-journal { margin: 0; max-height: 220px; overflow: auto; padding: 8px; border: 1px solid var(--trait); border-radius: 8px; font-family: var(--f-mono); font-size: 12px; color: var(--gris); white-space: pre-wrap; }
</style>
