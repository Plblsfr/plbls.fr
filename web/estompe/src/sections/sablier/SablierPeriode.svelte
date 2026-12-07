<script lang="ts">
  import { Icon, Segments, BoutonIcone } from '@plbls/ui-svelte'
  import { libelle, nomFleches, PERIODES, peutAvancer, peutReculer } from './periodes'
  import { sablier, type NavigationPeriode } from './sablier.svelte'

  let { etat = sablier }: { etat?: NavigationPeriode } = $props()
  const fleches = $derived(nomFleches(etat.periode))
</script>

<div class="sab-tete">
  <Segments class="sab-onglets" label="Période" valeur={etat.periode} onchange={(v) => etat.choisir(v)} options={PERIODES.map((p) => ({ valeur: p.id, label: p.label }))} />
  {#if etat.periode !== 'all'}
    <div class="sab-periode">
      <BoutonIcone icone="gauche" label={fleches[0]} disabled={!peutReculer(etat.periode, etat.date, etat.premierJour)} onclick={() => etat.reculer()} />
      <span aria-live="polite">{libelle(etat.periode, etat.date)}</span>
      <BoutonIcone icone="droite" label={fleches[1]} disabled={!peutAvancer(etat.periode, etat.date, etat.aujourdhui)} onclick={() => etat.avancer()} />
    </div>
  {/if}
</div>
