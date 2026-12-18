<script lang="ts">
  import { Bouton, Icon } from '@plbls/ui-svelte'
  import { familleVideo, nomLisible, quantification, taille, type Telechargement } from './ia'
  import { ia, texteErreur } from './ia.svelte'

  let { titre = 'Modèle', onerreur }: { titre?: string; onerreur: (m: string) => void } = $props()

  const modeles = $derived(ia.modelesVideo('modele'))
  const actif = $derived(ia.modeleVideoActif)
  const famille = $derived(familleVideo(actif))
  const local = $derived(modeles.find((m) => m.fichier === actif))
  const composants = $derived(ia.composantsVideo(actif))
  const enCours = (t: Telechargement) => ia.travaux.some((x) => x.libelle === t.fichier.chemin.split('/').pop())
</script>

<section>
  <h2>{titre}</h2>
  <select class="plbls-input plbls-select" aria-label="Modèle de vidéos" value={actif} onchange={(e) => ia.choisirModeleVideo(e.currentTarget.value)} disabled={!!ia.video}>
    {#each modeles as m (m.fichier)}<option value={m.fichier}>{nomLisible(m.fichier)}</option>{/each}
  </select>
  <p class="ia-detail">{[famille?.nom ?? 'Non reconnu', quantification(actif), local ? taille(local.taille) : null].filter(Boolean).join(' · ')}</p>
  {#each composants as c (c.role)}
    <div class="ia-ligne ia-composant">
      <span><Icon name={c.fichier ? 'check' : 'x'} size={14} /> {c.telechargement.libelle}</span>
      {#if !c.fichier}<Bouton variante="contour" compact icone="telecharge" disabled={enCours(c.telechargement)} onclick={() => ia.telecharger('videos', c.telechargement.depot, c.telechargement.fichier).catch((e) => onerreur(texteErreur(e)))}>{taille(c.telechargement.fichier.taille)}</Bouton>{/if}
    </div>
  {/each}
</section>

<style>
  .ia-composant span { display: inline-flex; align-items: center; gap: 6px; color: inherit; }
</style>
