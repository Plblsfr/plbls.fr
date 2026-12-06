<script lang="ts">
  import type { Jour, SourcePrix } from './api'
  import { CARBURANTS, STATUTS_PEAGE } from './feuille'
  import { centimesDe, duree, euros, jourDeDate, milliemesDe, prixLitre, saisieEuros } from './formats'

  let { jour, carburant = null, prixManuel = null, editable = false, onpeage, onprix }: {
    jour: Jour
    carburant?: keyof typeof CARBURANTS | null
    prixManuel?: number | null
    editable?: boolean
    onpeage?: (centimes: number | null) => void
    onprix?: (milliemes: number | null) => void
  } = $props()

  const SOURCES: Record<SourcePrix, string> = { trajet: 'moyenne des stations sur le trajet', national: 'moyenne nationale', manuel: 'prix saisi', aucune: 'prix inconnu' }

  let edition = $state<'' | 'peage' | 'prix'>('')
  let saisie = $state('')
  let invalide = $state(false)

  function ouvrir(quoi: 'peage' | 'prix') {
    edition = quoi
    invalide = false
    saisie = quoi === 'peage' ? saisieEuros(jour.peage.montant_cents) : prixManuel != null ? String(prixManuel / 1000).replace('.', ',') : jour.carburant?.prix_litre_mil ? String(jour.carburant.prix_litre_mil / 1000).replace('.', ',') : ''
  }

  function valider(e: SubmitEvent) {
    e.preventDefault()
    const v = edition === 'peage' ? centimesDe(saisie) : milliemesDe(saisie)
    if (Number.isNaN(v) || (edition === 'prix' && v !== null && (v < 100 || v > 9999))) return void (invalide = true)
    if (edition === 'peage') onpeage?.(v)
    else onprix?.(v)
    edition = ''
  }

  const sansPeage = $derived(jour.sans_peage)
</script>

<div class="voy-couts">
  <div class="voy-couts-lignes">
    <div class="voy-cout">
      <span>{carburant ? CARBURANTS[carburant] : 'Carburant'}</span>
      <strong>{jour.carburant ? euros(jour.carburant.montant_cents) : '—'}</strong>
      {#if jour.carburant}<span class="voy-lab" title={SOURCES[jour.carburant.source]}>{prixLitre(jour.carburant.prix_litre_mil)}{jour.carburant.source === 'manuel' ? ' · saisi' : ''}{jour.carburant.par_defaut ? ` · ${String(jour.carburant.conso_l_100 ?? '').replace('.', ',')} L/100 par défaut, choisissez un véhicule pour affiner` : ''}</span>{:else if prixManuel != null}<span class="voy-lab">{prixLitre(prixManuel)} · saisi, choisissez un véhicule pour le coût</span>{:else}<span class="voy-lab">choisissez un véhicule pour le coût</span>{/if}
      {#if editable && onprix}<button type="button" class="voy-lien-mini" aria-label="Modifier le prix du carburant" onclick={() => ouvrir('prix')}>Modifier</button>{/if}
    </div>
    <div class="voy-cout">
      <span>Péage</span>
      <strong>{euros(jour.peage.montant_cents)}</strong>
      {#if jour.peage.statut !== 'aucun'}<span class="voy-badge voy-badge--{jour.peage.statut}">{STATUTS_PEAGE[jour.peage.statut]}</span>{/if}
      {#if editable && onpeage}<button type="button" class="voy-lien-mini" aria-label="Modifier le péage du jour" onclick={() => ouvrir('peage')}>Modifier</button>{/if}
    </div>
    <div class="voy-cout">
      <span>Hôtel</span>
      {#if !jour.nuit}<span class="voy-lab">—</span>{:else if jour.hotel?.prix_nuit_cents == null}<span class="voy-lab">à saisir</span>{:else}<strong>{euros(jour.hotel.montant_cents)}</strong>{#if jour.hotel.nuits > 1}<span class="voy-lab">{jour.hotel.nuits} nuits</span>{/if}{/if}
    </div>
    {#if sansPeage}
      <p class="voy-lab voy-cout-compare">Sans péage : {euros(sansPeage.total_cents)} ({sansPeage.ecart_cents <= 0 ? '−' : '+'}{euros(Math.abs(sansPeage.ecart_cents))}) · {sansPeage.ecart_s >= 0 ? '+' : '−'}{duree(Math.abs(sansPeage.ecart_s))} de route</p>
    {/if}
  </div>
  <div class="voy-cout-total"><span class="voy-lab">{jourDeDate(jour.date)}</span><span class="voy-total">{euros(jour.total_cents)}</span></div>
  {#if edition}
    <form class="voy-cout-edition" onsubmit={valider}>
      <label class="voy-mini voy-mini--large">{edition === 'peage' ? 'Péage du jour (€)' : 'Prix du carburant pour tout le voyage (€/L)'}<input inputmode="decimal" bind:value={saisie} aria-invalid={invalide} /></label>
      <button type="submit" class="plbls-button plbls-button--compact">OK</button>
      {#if edition === 'peage' && jour.peage.statut === 'manuel'}<button type="button" class="plbls-button plbls-button--compact plbls-button--contour" onclick={() => { onpeage?.(null); edition = '' }}>Calculé : {euros(jour.peage.calcule_cents)}</button>{/if}
      {#if edition === 'prix' && prixManuel != null}<button type="button" class="plbls-button plbls-button--compact plbls-button--contour" onclick={() => { onprix?.(null); edition = '' }}>Prix du trajet</button>{/if}
      <button type="button" class="plbls-button plbls-button--compact plbls-button--discret" onclick={() => (edition = '')}>Annuler</button>
      {#if invalide}<p class="voy-erreur" role="alert">Montant invalide.</p>{/if}
    </form>
  {/if}
</div>
