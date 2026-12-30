<script module lang="ts">
  import { untrack } from 'svelte'
  import { cheminDe } from '../../socle/lib/historique'
  import { router } from '../../socle/lib/route.svelte'

  export function suivrePeriode(etat: NavigationPeriode) {
    const chemin = cheminDe(router.adresse)
    const voulue = PERIODES.find((p) => p.id === router.parametre('periode'))
    if (voulue) {
      etat.periode = voulue.id
      etat.date = router.parametre('date') || etat.aujourdhui
    }
    $effect(() => {
      void router.visite
      const { periode, date } = etat
      untrack(() => { if (cheminDe(router.adresse) === chemin) router.regler({ periode: periode === etat.defaut && date === etat.aujourdhui ? '' : periode, date: date === etat.aujourdhui ? '' : date }) })
    })
  }
</script>

<script lang="ts">
  import { Segments, BoutonIcone } from '@plbls/ui-svelte'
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
