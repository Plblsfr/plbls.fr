<script lang="ts">
  import { prefs } from '../lib/prefs.svelte'
  import { demanderEmplacement, pilote } from '../lib/telechargements.svelte'

  const driver = pilote()
  const dossier = driver.dossier
  const demander = $derived(demanderEmplacement(driver))

  function basculer(e: Event) {
    const oui = (e.currentTarget as HTMLInputElement).checked
    prefs.telechargementDemander = oui === !driver.telephone ? null : oui
    prefs.save()
  }

  async function changerDossier() {
    const choisi = await dossier?.choisir()
    if (!choisi) return
    prefs.telechargementDossier = choisi
    prefs.save()
  }

  function dossierParDefaut() {
    prefs.telechargementDossier = null
    prefs.save()
  }
</script>

<section class="p-section">
  <h3 class="p-sec">Téléchargements</h3>
  <div class="p-carte">
    {#if driver.selecteur}
      <label class="plbls-toggle">
        <input class="plbls-toggle__input" type="checkbox" checked={demander} onchange={basculer} aria-describedby="p-tlc-aide" />
        <span class="plbls-toggle__piste"></span>
        <span class="plbls-toggle__texte">Demander où enregistrer chaque fichier</span>
      </label>
    {/if}
    <p class="v-note p-aide" id="p-tlc-aide">
      {#if !driver.selecteur}Ce navigateur ne sait pas ouvrir la fenêtre de choix de l’emplacement : il enregistre les fichiers selon ses propres réglages (dossier de téléchargement, ou question à chaque fichier).
      {:else if demander}Une fenêtre s’ouvre à chaque téléchargement pour choisir le dossier et le nom du fichier.
      {:else if dossier}Les fichiers vont directement dans le dossier ci-dessous.
      {:else}Les fichiers vont dans le dossier de téléchargement du navigateur.{/if}
    </p>
    {#if dossier && !demander}
      <div class="p-ligne">
        <span class="p-grow truncate" title={prefs.telechargementDossier ?? undefined}>Dossier : <span class="v-mono">{dossier.libelle(prefs.telechargementDossier)}</span>{prefs.telechargementDossier ? '' : ' (par défaut)'}</span>
        <button class="plbls-button plbls-button--compact plbls-button--contour" onclick={changerDossier}>Changer…</button>
        {#if prefs.telechargementDossier}<button class="plbls-button plbls-button--compact plbls-button--discret" onclick={dossierParDefaut}>Par défaut</button>{/if}
      </div>
    {/if}
  </div>
</section>
