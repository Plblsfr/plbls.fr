<script lang="ts">
  import { Attente, Bouton } from '@plbls/ui-svelte'
  import type { Hebergement, HebergementChoisi, Hotel } from './api'
  import { centimesDe, kmPrecis, saisieEuros } from './formats'

  let { liste = [], choisi = null, fixee = false, hotel, chargement = false, erreur = '', desactive = false, reessayer, onchoisir, onhotel, onliberer }: {
    liste?: Hebergement[]
    choisi?: HebergementChoisi | null
    fixee?: boolean
    hotel: Hotel
    chargement?: boolean
    erreur?: string
    desactive?: boolean
    reessayer?: () => unknown
    onchoisir: (h: Hebergement) => void
    onhotel: (h: Hotel) => void
    onliberer: () => void
  } = $props()

  let prix = $state('')
  let nuits = $state(1)
  let lien = $state('')
  let invalide = $state('')
  $effect(() => { prix = saisieEuros(hotel.prix_nuit_cents); nuits = hotel.nuits; lien = hotel.lien })

  function enregistrer() {
    const c = centimesDe(prix)
    if (Number.isNaN(c)) return void (invalide = 'Prix invalide.')
    lien = lien.trim().replace(/^http:\/\//i, 'https://')
    if (lien && !/^https?:\/\//i.test(lien)) lien = `https://${lien}`
    if (lien && !/^https:\/\/[^\s/]+\.[^\s]+$/i.test(lien)) return void (invalide = 'Ce lien n’est pas valable : copie l’adresse complète de la page.')
    invalide = ''
    if (c === hotel.prix_nuit_cents && nuits === hotel.nuits && lien === hotel.lien) return
    onhotel({ prix_nuit_cents: c, nuits: Math.min(30, Math.max(1, Math.round(nuits) || 1)), lien })
  }
</script>

<div class="voy-hotels">
  {#if choisi}
    <div class="voy-hotel voy-hotel--choisi">
      <span class="voy-num voy-num--actif" aria-hidden="true">✓</span>
      <span class="voy-hotel-nom">{choisi.nom}</span>
      <Bouton variante="lien" disabled={desactive} onclick={onliberer}>Changer</Bouton>
    </div>
    {#if choisi.site_web}<a class="voy-lab" href={choisi.site_web} target="_blank" rel="noopener noreferrer">Site de l’hébergement</a>{/if}
  {:else if fixee}
    <p class="voy-lab">Nuit à un lieu choisi : saisis le prix de l’hébergement si tu le connais.</p>
  {:else if chargement || (erreur && reessayer)}
    <Attente {erreur} reessayer={() => reessayer?.()} texte="Recherche des hébergements…" />
  {:else if erreur}
    <p class="voy-lab" role="status">{erreur}</p>
  {:else if !liste.length}
    <p class="voy-lab">Aucun hébergement connu dans ce rayon : élargis-le ou place la nuit à la main.</p>
  {:else}
    <ul class="voy-hotels-liste" aria-label="Hébergements proposés">
      {#each liste as h, i (h.id)}
        <li>
          <button type="button" class="voy-hotel" disabled={desactive} onclick={() => onchoisir(h)}>
            <span class="voy-num" aria-hidden="true">{i + 1}</span>
            <span class="voy-hotel-nom">{h.nom}</span>
            <span class="voy-hotel-info">{h.categorie || 'Hébergement'} · {kmPrecis(h.distance_km)}</span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  {#if choisi || fixee || hotel.prix_nuit_cents != null}
    <div class="voy-hotel-prix">
      <label class="voy-mini voy-mini--large">Prix / nuit<input inputmode="decimal" placeholder="—" disabled={desactive} bind:value={prix} onchange={enregistrer} /><span aria-hidden="true">€</span></label>
      <label class="voy-mini">Nuits<input type="number" min="1" max="30" disabled={desactive} bind:value={nuits} onchange={enregistrer} /></label>
      <label class="voy-mini voy-mini--plein">Lien<input inputmode="url" placeholder="https://…" maxlength="500" disabled={desactive} bind:value={lien} onchange={enregistrer} /></label>
      {#if invalide}<p class="voy-erreur" role="alert">{invalide}</p>{/if}
    </div>
  {/if}
</div>
