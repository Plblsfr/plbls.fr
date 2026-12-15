<script lang="ts">
  import { Bouton, BoutonIcone, Icon } from '@plbls/ui-svelte'
  import { baseImage, familleImage, loraCompatible, nomLisible, quantification, taille, usageModele, type Action, type Telechargement } from './ia'
  import { ia, texteErreur } from './ia.svelte'

  let { action, complet = true, onerreur }: { action: Action; complet?: boolean; onerreur: (m: string) => void } = $props()

  const r = $derived(ia.reglages[action])
  const modeles = $derived(ia.modelesPour(action))
  const actif = $derived(ia.modeleActif(action))
  const famille = $derived(familleImage(actif))
  const local = $derived(modeles.find((m) => m.fichier === actif))
  const composants = $derived(ia.composants(actif))
  const id = $derived(`ia-${action}`)
  const loras = $derived(ia.modeles.filter((m) => m.genre === 'loras' && !r.loras.some((l) => l.fichier === m.fichier)).sort((a, b) => Number(loraCompatible(b.fichier, actif) !== false) - Number(loraCompatible(a.fichier, actif) !== false)))

  function ajouterLora(fichier: string) {
    if (fichier) r.loras = [...r.loras, { fichier, poids: 0.8 }]
  }

  const enCours = (t: Telechargement) => ia.travaux.some((x) => x.libelle === t.fichier.chemin.split('/').pop())
  const telecharger = (t: Telechargement) => ia.telecharger('images', t.depot, t.fichier).catch((e) => onerreur(texteErreur(e)))
  const nombre = (n: number) => n.toLocaleString('fr-FR', { maximumFractionDigits: 1 })
</script>

<section>
  <h2>{action === 'creation' ? 'Création' : 'Retouche'}</h2>
  {#if modeles.length}
    <select class="plbls-input plbls-select" aria-label={action === 'creation' ? 'Modèle de création' : 'Modèle de retouche'} value={actif} onchange={(e) => ia.choisirModeleImage(action, e.currentTarget.value)} disabled={!!ia.generation}>
      {#each modeles as m (m.fichier)}<option value={m.fichier}>{nomLisible(m.fichier)}</option>{/each}
    </select>
    <p class="ia-detail">{[usageModele('images', actif).split(' · demande aussi')[0], quantification(actif), local ? taille(local.taille) : null].filter(Boolean).join(' · ')}</p>
  {:else}
    <p class="ia-detail">{action === 'creation' ? 'Aucun modèle de création.' : 'Aucun modèle de retouche.'} Ajoute-en un depuis la page Modèles.</p>
  {/if}
  {#if action === 'retouche' && modeles.length && !famille.retouche}
    <p class="ia-detail">Ce modèle redessine toute l’image (visages compris). Pour ne changer que ce qui est demandé, prends un modèle d’édition comme Qwen-Image-Edit.</p>
  {/if}
  {#each composants as c (c.role)}
    <div class="ia-ligne ia-composant">
      <span><Icon name={c.fichier ? 'check' : 'x'} size={14} /> {c.telechargement.libelle}</span>
      {#if !c.fichier}<Bouton variante="contour" compact icone="telecharge" disabled={enCours(c.telechargement)} onclick={() => telecharger(c.telechargement)}>{taille(c.telechargement.fichier.taille)}</Bouton>{/if}
    </div>
  {/each}
  {#if modeles.length && (r.loras.length || loras.length)}
    {#each r.loras as l, i (l.fichier)}
      <div class="plbls-field">
        <div class="ia-ligne">
          <label class="plbls-field__label v-ell" for="{id}-lora-{i}" title={l.fichier}>{nomLisible(l.fichier)}</label>
          <span class="ia-ligne"><span>{nombre(l.poids)}</span><BoutonIcone icone="x" taille="sm" label="Retirer {nomLisible(l.fichier)}" onclick={() => (r.loras = r.loras.filter((_, j) => j !== i))} /></span>
        </div>
        <input id="{id}-lora-{i}" type="range" min="-1" max="2" step="0.05" bind:value={l.poids} />
        {#if loraCompatible(l.fichier, actif) === false}<span class="v-note ia-alerte">LoRA pour {baseImage(l.fichier)}, le modèle est {baseImage(actif)} : il risque de ne rien faire ou d’abîmer l’image.</span>{/if}
      </div>
    {/each}
    {#if loras.length}
      <select class="plbls-input plbls-select" aria-label="Ajouter un LoRA" value="" onchange={(e) => { ajouterLora(e.currentTarget.value); e.currentTarget.value = '' }}>
        <option value="">Ajouter un LoRA…</option>
        {#each loras as m (m.fichier)}<option value={m.fichier}>{nomLisible(m.fichier)}{loraCompatible(m.fichier, actif) === false ? ` (pour ${baseImage(m.fichier)})` : ''}</option>{/each}
      </select>
    {/if}
  {/if}
  {#if complet && modeles.length}
    <div class="plbls-field">
      <label class="plbls-field__label ia-ligne" for="{id}-etapes"><span>Étapes</span><span>{r.etapes}</span></label>
      <input id="{id}-etapes" type="range" min="1" max="60" bind:value={r.etapes} />
    </div>
    <div class="plbls-field">
      <label class="plbls-field__label ia-ligne" for="{id}-guidage"><span>Guidage</span><span>{nombre(r.guidage)}</span></label>
      <input id="{id}-guidage" type="range" min="0" max="15" step="0.5" bind:value={r.guidage} />
      <span class="v-note">Par défaut pour {famille.nom} : {famille.reglages.etapes} étapes, guidage {nombre(famille.reglages.guidage)}.</span>
    </div>
    {#if action === 'retouche' && !famille.retouche}
      <div class="plbls-field">
        <label class="plbls-field__label ia-ligne" for="{id}-force"><span>Force de modification</span><span>{nombre(ia.reglages.force)}</span></label>
        <input id="{id}-force" type="range" min="0.1" max="1" step="0.05" bind:value={ia.reglages.force} />
        <span class="v-note">Bas : proche de l’image d’origine. Haut : suit surtout la description.</span>
      </div>
    {/if}
  {/if}
</section>

<style>
  .ia-alerte { color: var(--danger, var(--rose-fonce)); }
  .ia-composant span { display: inline-flex; align-items: center; gap: 6px; color: inherit; }
</style>
