<script lang="ts">
  import { BoutonIcone, Icon, pluriel } from '@plbls/ui-svelte'
  import { etat } from './etat.svelte'
  import Panneau from './Panneau.svelte'
  import { age, aRemplir, type Entree, generer, lisible, renouvelable, siteDe } from './variables'

  let { e, bloc, prefixe = '', ligne = false }: { e: Entree; bloc: string; prefixe?: string; ligne?: boolean } = $props()

  const cle = $derived(`${bloc} ${e.nom}`)
  const sites = $derived(etat.donnees!.sites)
  const site = $derived(siteDe(e, sites))
  const ici = $derived(e.vars.length > 1 ? e.vars.filter((v) => v.places.some((p) => p.service === bloc)).map((v) => v.name).join(' et ') || e.nom : e.nom)
  const court = $derived(prefixe && ici.startsWith(prefixe) ? ici.slice(prefixe.length).replace(/^_+/, '') : ici)
  const vide = $derived(!e.remplie && !aRemplir(e))
  const valeur = $derived(e.differe ? 'plusieurs valeurs' : aRemplir(e) ? 'à remplir' : vide ? 'vide' : e.secret || e.valeur === null ? '••••••' : lisible(e.valeur))
  const sous = $derived(ligne ? (e.services.length > 2 ? pluriel(e.services.length, 'service') : e.services.join(', ')) : bloc === 'renouveler' ? `${age(e, Date.now())} jours` : ['remplir', 'partagees'].includes(bloc) ? (e.services.length === 1 ? e.services[0] : pluriel(e.services.length, 'service')) : '')
  function renouveler() {
    etat.modifier(e.nom, { valeur: generer(etat.tirer(e.nom)) })
    if (e.note) etat.ouverte = cle
  }
</script>

{#if etat.ouverte === cle}<Panneau {e} />
{:else}
  <div class="vr-case" class:ligne class:manque={aRemplir(e) || e.differe} class:change={e.touches.length > 0} class:retiree={!e.services.length}>
    <button class="vr-ouvrir" data-case={cle} onclick={() => (etat.ouverte = cle)}>
      <span class="vr-nom">{#each court.split('_') as m, i (i)}{#if i}_<wbr>{/if}{m}{/each}</span>
      {#if !ligne}<b class="vr-val" class:vide>{valeur}</b>{/if}
      {#if sous}<span class="vr-sous">{sous}</span>{/if}
      {#if e.touches.length}<span class="v-sr">modifiée, pas encore envoyée</span>{/if}
      {#if e.perte && !ligne}<span class="vr-perte" title="Perte de données si on la change"><Icon name="alerte" size={16} /><span class="v-sr">Perte de données si on la change</span></span>{/if}
    </button>
    {#if renouvelable(e, sites)}<BoutonIcone icone="actualise" label="Renouveler {e.nom}" titre="Renouveler" onclick={renouveler} />{/if}
    {#if site && !ligne}<a class="v-ib" href={site.url} target="_blank" rel="noopener noreferrer" aria-label="Ouvrir {site.name} pour {e.nom}" title="Ouvrir {site.name}"><Icon name="external" size={18} /></a>{/if}
  </div>
{/if}
