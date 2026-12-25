<script lang="ts">
  import { Bouton, Etiquette } from '@plbls/ui-svelte'
  import { tick } from 'svelte'
  import type { Jour, SourcePrix } from './api'
  import { avecCarburant, CARBURANTS, STATUTS_PEAGE, total } from './feuille'
  import { centimesDe, duree, euros, jourDeDate, milliemesDe, prixLitre, saisieEuros } from './formats'

  let { jour, carburant = null, prixManuel = null, editable = false, onpeage, onprix, onvehicule }: {
    jour: Jour
    carburant?: keyof typeof CARBURANTS | null
    prixManuel?: number | null
    editable?: boolean
    onpeage?: (centimes: number | null) => void
    onprix?: (milliemes: number | null) => void
    onvehicule?: () => void
  } = $props()

  const SOURCES: Record<SourcePrix, string> = { trajet: 'moyenne des stations du trajet', national: 'moyenne nationale', manuel: 'saisi', aucune: '' }

  let edition = $state<'' | 'peage' | 'prix'>('')
  let saisie = $state('')
  let invalide = $state(false)
  let champ = $state<HTMLInputElement>()

  const inconnu = $derived(jour.carburant?.source === 'aucune')

  async function ouvrir(quoi: 'peage' | 'prix') {
    edition = quoi
    invalide = false
    saisie = quoi === 'peage' ? saisieEuros(jour.peage.montant_cents) : prixManuel != null ? String(prixManuel / 1000).replace('.', ',') : jour.carburant?.prix_litre_mil ? String(jour.carburant.prix_litre_mil / 1000).replace('.', ',') : ''
    await tick()
    champ?.focus()
    champ?.scrollIntoView?.({ block: 'center' })
  }

  function valider(e: SubmitEvent) {
    e.preventDefault()
    const v = edition === 'peage' ? centimesDe(saisie) : milliemesDe(saisie)
    if (Number.isNaN(v) || (edition === 'prix' && v !== null && (v < 100 || v > 9999))) return void (invalide = true)
    if (edition === 'peage') onpeage?.(v)
    else onprix?.(v)
    edition = ''
  }

  const sansPeage = $derived(avecCarburant(jour) ? jour.sans_peage : null)
</script>

<div class="voy-couts">
  <div class="voy-couts-lignes">
    <div class="voy-cout">
      <span>{carburant ? CARBURANTS[carburant] : 'Carburant'}</span>
      {#if inconnu}
        <strong>Prix inconnu</strong>
        {#if editable && onprix}<Bouton variante="lien" compact aria-label="Saisir le prix du carburant" onclick={() => void ouvrir('prix')}>Saisir</Bouton>{/if}
      {:else}
        {#if jour.carburant}
          <strong>{euros(jour.carburant.montant_cents)}</strong>
          <span class="voy-lab">{prixLitre(jour.carburant.prix_litre_mil)} · {SOURCES[jour.carburant.source]}{jour.carburant.par_defaut ? ` · ${String(jour.carburant.conso_l_100 ?? '').replace('.', ',')} L/100 par défaut` : ''}</span>
        {:else}
          <strong>—</strong>
          {#if prixManuel != null}<span class="voy-lab">{prixLitre(prixManuel)} · saisi</span>{/if}
        {/if}
        {#if editable && onprix}<Bouton variante="lien" compact aria-label="Modifier le prix du carburant" onclick={() => void ouvrir('prix')}>Modifier</Bouton>{/if}
      {/if}
      {#if editable && onvehicule && (!jour.carburant || jour.carburant.par_defaut)}<Bouton variante="lien" compact onclick={onvehicule}>Choisir ma voiture</Bouton>{/if}
    </div>
    <div class="voy-cout">
      <span>Péage</span>
      <strong>{euros(jour.peage.montant_cents)}</strong>
      {#if jour.peage.statut !== 'aucun'}<Etiquette ton={jour.peage.statut === 'estime' ? 'neutre' : 'rose'}>{STATUTS_PEAGE[jour.peage.statut]}</Etiquette>{/if}
      {#if editable && onpeage}<Bouton variante="lien" compact aria-label="Modifier le péage du jour" onclick={() => void ouvrir('peage')}>Modifier</Bouton>{/if}
    </div>
    <div class="voy-cout">
      <span>Hôtel</span>
      {#if !jour.nuit}<span class="voy-lab">—</span>{:else if jour.hotel?.prix_nuit_cents == null}<span class="voy-lab">à saisir</span>{:else}<strong>{euros(jour.hotel.montant_cents)}</strong>{#if jour.hotel.nuits > 1}<span class="voy-lab">{jour.hotel.nuits} nuits</span>{/if}{/if}
    </div>
    {#if sansPeage}
      <p class="voy-lab voy-cout-compare">Sans péage : {euros(sansPeage.total_cents)} ({sansPeage.ecart_cents <= 0 ? '−' : '+'}{euros(Math.abs(sansPeage.ecart_cents))}) · {sansPeage.ecart_s >= 0 ? '+' : '−'}{duree(Math.abs(sansPeage.ecart_s))} de route</p>
    {/if}
  </div>
  <div class="voy-cout-total"><span class="voy-lab">{jourDeDate(jour.date)}</span><span class="voy-total">{total(jour.total_cents, true)}</span>{#if !avecCarburant(jour)}<span class="voy-lab">hors carburant</span>{/if}</div>
  {#if edition}
    <form class="voy-cout-edition" onsubmit={valider}>
      <label class="voy-mini voy-mini--large">{edition === 'peage' ? 'Péage du jour (€)' : 'Prix du carburant pour tout le voyage (€/L)'}<input bind:this={champ} inputmode="decimal" bind:value={saisie} aria-invalid={invalide} /></label>
      <Bouton compact type="submit">OK</Bouton>
      {#if edition === 'peage' && jour.peage.statut === 'manuel'}<Bouton variante="contour" compact onclick={() => { onpeage?.(null); edition = '' }}>Calculé : {euros(jour.peage.calcule_cents)}</Bouton>{/if}
      {#if edition === 'prix' && prixManuel != null}<Bouton variante="contour" compact onclick={() => { onprix?.(null); edition = '' }}>Prix du trajet</Bouton>{/if}
      <Bouton variante="discret" compact onclick={() => (edition = '')}>Annuler</Bouton>
      {#if invalide}<p class="voy-erreur" role="alert">Montant invalide.</p>{/if}
    </form>
  {/if}
</div>
