<script lang="ts">
  import { Alerte, Bouton, Interrupteur, pluriel } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { nativeBridge } from './bridge'
  import { basculer, choisis, parseDossiers, parseEtat } from './pellicule'

  const pont = nativeBridge()
  let etat = $state(parseEtat(pont?.pelliculeEtat?.() ?? ''))
  let dossiers = $state(parseDossiers(pont?.pelliculeDossiers?.() ?? '[]'))
  const retenus = $derived(choisis(etat, dossiers))
  let refuse = $state(false)
  const date = new Intl.DateTimeFormat('fr-FR', { dateStyle: 'medium', timeStyle: 'short' })

  const enregistrer = (r: { actif?: boolean; wifi?: boolean; dossiers?: string[] }) => {
    pont?.pelliculeEnregistrer?.(JSON.stringify(r))
    etat = parseEtat(pont?.pelliculeEtat?.() ?? '')
  }

  function activer(oui: boolean) {
    if (oui && etat.acces !== 'ok') pont?.pelliculeDemanderAcces?.()
    enregistrer({ actif: oui })
  }

  onMount(() => {
    const t = setInterval(() => {
      if (!pont?.pelliculeEtat) return
      const avant = etat.acces
      etat = parseEtat(pont.pelliculeEtat())
      if (avant !== 'ok' && etat.acces === 'ok') dossiers = parseDossiers(pont.pelliculeDossiers?.() ?? '[]')
    }, 1500)
    return () => clearInterval(t)
  })
</script>

<section class="p-section">
  <h3 class="p-sec">Sauvegarde des photos</h3>
  <div class="p-carte">
    <Interrupteur checked={etat.actif} onchange={activer} aria-describedby="p-pel-aide">Sauvegarder les photos et vidéos dans Pellicule</Interrupteur>
    <p class="v-note p-aide" id="p-pel-aide">
      Les nouvelles photos partent toutes seules, originaux intacts. Une photo supprimée du téléphone va dans la corbeille de Pellicule (30 jours), et inversement.
    </p>
    {#if etat.actif}
      <Interrupteur checked={etat.wifi} onchange={(oui) => enregistrer({ wifi: oui })}>Seulement en Wi-Fi</Interrupteur>
    {/if}
  </div>

  {#if etat.actif && etat.acces !== 'ok'}
    <Alerte ton="attention" titre={etat.acces === 'partiel' ? 'Accès limité à quelques photos' : 'Accès aux photos refusé'}>
      Pellicule a besoin de toutes les photos et vidéos du téléphone pour les sauvegarder.
      {#snippet action()}<Bouton variante="lien" compact onclick={() => pont?.pelliculeDemanderAcces?.()}>Autoriser</Bouton>{/snippet}
    </Alerte>
  {/if}

  {#if etat.aConfirmer}
    <Alerte ton="attention" titre={`${pluriel(etat.aConfirmer, 'photo ou vidéo supprimée', 'photos et vidéos supprimées')} du téléphone`}>
      Au-delà de 50 d’un coup, Pellicule demande ton accord avant de les mettre à sa corbeille.
      {#snippet action()}
        <Bouton variante="lien" compact onclick={() => pont?.pelliculeRepondre?.(true)}>Mettre à la corbeille</Bouton>
        <Bouton variante="lien" compact onclick={() => pont?.pelliculeRepondre?.(false)}>Les garder</Bouton>
      {/snippet}
    </Alerte>
  {/if}

  {#if etat.actif}
    <div class="p-carte">
      <p role="status">
        {#if etat.enCours && etat.restants}Envoi en cours : {pluriel(etat.restants, 'élément restant', 'éléments restants')}{etat.fichier ? ` (${etat.fichier})` : ''}
        {:else if etat.enCours}Vérification en cours…
        {:else if etat.derniere}Dernière sauvegarde le {date.format(etat.derniere)}
        {:else}En attente de la première sauvegarde{/if}
      </p>
      <p class="v-note">{pluriel(etat.envoyes, 'élément sauvegardé', 'éléments sauvegardés')} depuis ce téléphone.</p>
      {#if etat.erreur}<p class="v-note" role="alert">{etat.erreur}</p>{/if}
      <Bouton variante="contour" compact disabled={etat.enCours} onclick={() => pont?.pelliculeLancer?.()}>Sauvegarder maintenant</Bouton>
    </div>

    {#if dossiers.length}
      <h3 class="p-sec">Dossiers sauvegardés</h3>
      <div class="p-carte">
        {#each dossiers as d (d.id)}
          <Interrupteur checked={retenus.has(d.id)} onchange={(oui) => enregistrer({ dossiers: basculer(etat, dossiers, d.id, oui) })}>{d.label} · {pluriel(d.nombre, 'élément')}</Interrupteur>
        {/each}
      </div>
    {/if}

    {#if etat.gestionPossible}
      <h3 class="p-sec">Suppressions venues de Pellicule</h3>
      <div class="p-carte">
        <p class="v-note p-aide">
          {#if etat.gestion}Une photo supprimée dans Pellicule part aussi dans la corbeille du téléphone à l’ouverture de l’app.
          {:else}Sans cette autorisation, Android demande une confirmation à chaque photo supprimée dans Pellicule.{/if}
        </p>
        {#if !etat.gestion}<Bouton variante="contour" compact onclick={() => pont?.pelliculeDemanderGestion?.()}>Autoriser la gestion des médias</Bouton>{/if}
      </div>
    {/if}
  {/if}

  {#if pont?.pelliculeRaccourci}
    <h3 class="p-sec">Écran d’accueil</h3>
    <div class="p-carte">
      <p class="v-note p-aide">Une icône Pellicule sur l’écran d’accueil ouvre directement tes photos, comme une app à part. Aussi accessible par un appui long sur l’icône Plbls.</p>
      {#if refuse}<p class="v-note" role="alert">Ce lanceur n’accepte pas l’ajout d’icônes : fais un appui long sur l’icône Plbls, puis glisse « Pellicule » sur l’écran d’accueil.</p>{/if}
      <Bouton variante="contour" compact onclick={() => (refuse = !pont?.pelliculeRaccourci?.())}>Ajouter Pellicule à l’écran d’accueil</Bouton>
    </div>
  {/if}
</section>
