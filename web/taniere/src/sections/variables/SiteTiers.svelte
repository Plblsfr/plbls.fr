<script lang="ts">
  import { Bouton } from '@plbls/ui-svelte'
  import { etat } from './etat.svelte'
  import Services from './Services.svelte'
  import { adresse, type Site } from './variables'

  let { site, fermer }: { site: Site | null; fermer: () => void } = $props()

  // svelte-ignore state_referenced_locally
  let nom = $state(site?.name ?? '')
  // svelte-ignore state_referenced_locally
  let lien = $state(site?.url ?? '')
  // svelte-ignore state_referenced_locally
  let cles = $state<string[]>(site?.keys ?? [])
  let occupe = $state(false)
  const sites = $derived(etat.donnees!.sites)
  const url = $derived(adresse(lien))
  const pris = $derived(sites.some((s) => s !== site && s.name === nom.trim()))
  const possibles = $derived(etat.entrees.flatMap((e) => e.vars).filter((v) => v.external || cles.includes(v.name)).map((v) => ({ nom: v.name, coche: cles.includes(v.name) })))

  async function garder(l: Site[]) {
    occupe = true
    if (await etat.sites(l)) fermer()
    occupe = false
  }
  function valider(e: SubmitEvent) {
    e.preventDefault()
    if (!nom.trim() || !url || pris) return
    const neuf = { name: nom.trim(), url: url.href, keys: cles }
    const autres = sites.map((s) => (s === site ? neuf : { ...s, keys: s.keys.filter((k) => !cles.includes(k)) }))
    void garder(site ? autres : [...autres, neuf])
  }
</script>

<form class="vr-panneau" aria-label={site ? `Modifier ${site.name}` : 'Ajouter un site tiers'} onsubmit={valider}>
  <div class="vr-deux">
    <!-- svelte-ignore a11y_autofocus -->
    <label class="ad-champ">Nom<input class="plbls-input" autocomplete="off" maxlength="60" autofocus={!site} bind:value={nom} /></label>
    <label class="ad-champ">Lien de la page des clés<input class="plbls-input" type="text" inputmode="url" autocomplete="off" autocapitalize="off" spellcheck="false" placeholder="https://…" bind:value={lien} /></label>
  </div>
  {#if pris}<p role="alert">Un site porte déjà ce nom.</p>{:else if lien.trim().length > 8 && !url}<p role="alert">Il faut une adresse complète en https.</p>{/if}
  <div class="vr-bloc"><p>Clés qui se renouvellent là-bas</p><Services large choix={possibles} basculer={(k, oui) => (cles = oui ? [...cles, k] : cles.filter((x) => x !== k))} /></div>
  <div class="ad-rang vr-fin">
    {#if site}<Bouton variante="contour" danger disabled={occupe} onclick={() => garder(sites.filter((s) => s !== site))}>Retirer</Bouton>{/if}
    <Bouton variante="contour" onclick={fermer}>Fermer</Bouton>
    <Bouton type="submit" {occupe} disabled={!nom.trim() || !url || pris}>OK</Bouton>
  </div>
</form>
