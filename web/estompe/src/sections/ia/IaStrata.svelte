<script lang="ts">
  import { Bouton, Etiquette } from '@plbls/ui-svelte'
  import { taille } from './ia'
  import { ia } from './ia.svelte'
  import IaTravaux from './IaTravaux.svelte'

  let { tenter }: { tenter: (f: () => Promise<unknown>) => Promise<void> } = $props()
  const etat = $derived(ia.etat?.strata)
  const prepare = $derived(ia.journalStrata?.id || null)

  $effect(() => {
    if (etat?.installe && !ia.strata.length) void tenter(() => ia.chargerStrata())
  })
</script>

<section>
  <h2 class="side-title">Strata (expérimental)</h2>
  <ul class="ia-liste">
    <li>
      <div class="grow ia-infos"><strong>Strata</strong><span class="v-note">Moteur à part pour quelques gros modèles MoE : la carte graphique garde les experts les plus utilisés, le processeur calcule les autres{etat?.version ? ` · version ${etat.version}` : ''}</span></div>
      {#if etat?.installe}<Etiquette ton="ok">Installé</Etiquette>{:else if !ia.travaux.some((t) => t.id === 'moteur-strata')}<Bouton variante="contour" compact icone="telecharge" onclick={() => tenter(() => ia.installerStrata())}>Installer</Bouton>{/if}
    </li>
    {#each ia.strata as m (m.id)}
      <li>
        <div class="grow ia-infos"><strong>{m.nom}</strong><span class="v-note">{taille(m.taille)} · pour une {m.memoire}</span></div>
        {#if m.actif}<Etiquette ton="ok">Chargé</Etiquette><Bouton variante="contour" compact onclick={() => tenter(() => ia.arreterStrata())}>Arrêter</Bouton>
        {:else if prepare === m.id}<Bouton variante="contour" compact onclick={() => ia.annuler(m.id)}>Annuler</Bouton>
        {:else if !prepare}<Bouton variante="contour" compact icone={m.prepare ? undefined : 'telecharge'} onclick={() => tenter(() => ia.preparerStrata(m.id))}>{m.prepare ? 'Charger' : 'Préparer'}</Bouton>{/if}
      </li>
    {/each}
  </ul>
  <IaTravaux prefixe="moteur-strata" />
  {#if ia.journalStrata}<pre class="ia-journal">{ia.journalStrata.lignes.slice(-12).join('\n') || 'Démarrage de Strata…'}</pre>{/if}
  <p class="v-note">Strata (licence MIT) est téléchargé depuis GitHub et vérifié avec sa somme SHA-256 ; il apporte son propre Python. « Préparer » télécharge le moteur pour ta carte graphique (NVIDIA ou AMD, plusieurs centaines de Mo) puis le modèle (plus de 10 Go), et le démarre. Un modèle préparé apparaît dans le choix du modèle des discussions. Windows seulement, sans réglages du moteur ni outils garantis.</p>
</section>

<style>
  section { display: flex; flex-direction: column; gap: var(--espace-2); }
  .ia-liste { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .ia-liste li { display: flex; align-items: center; gap: 10px; padding: 8px 4px; border-bottom: 1px solid var(--trait); min-width: 0; }
  .ia-infos { display: flex; flex-direction: column; min-width: 0; }
  .ia-journal { margin: 0; max-height: 220px; overflow: auto; padding: 8px; border: 1px solid var(--trait); border-radius: 8px; font-family: var(--f-mono); font-size: 12px; color: var(--gris); white-space: pre-wrap; }
</style>
