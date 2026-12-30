<script lang="ts">
  import { Bouton, BoutonIcone, Icon, Loader, confirmer, fermableParRetour, menuFrom, pieger, type IconName } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import { notify } from '../../../socle/lib/ui'
  import type { Media } from '../api'
  import { pellicule } from '../pellicule.svelte'
  import { Editeur, type Onglet } from './etat.svelte'
  import { copiable } from './modele'
  import Historique from './Historique.svelte'
  import Panneau from './Panneau.svelte'
  import Scene from './Scene.svelte'

  let { media, onclose }: { media: Media; onclose: () => void } = $props()

  const ed = new Editeur(untrack(() => media))
  let largeur = $state(typeof innerWidth === 'number' ? innerWidth : 0)
  const large = $derived(largeur >= 900)
  let plus = $state<HTMLButtonElement>()
  let demande = false

  const ONGLETS: { cle: Onglet; label: string; long: string; icone: IconName }[] = [
    { cle: 'suggestions', label: 'Suggestions', long: 'Suggestions', icone: 'etincelle' },
    { cle: 'recadrer', label: 'Recadrer', long: 'Recadrer et redresser', icone: 'recadre' },
    { cle: 'reglages', label: 'Réglages', long: 'Réglages', icone: 'curseurs' },
    { cle: 'filtres', label: 'Filtres', long: 'Filtres et préréglages', icone: 'filtre' },
    { cle: 'retouche', label: 'Retouche', long: 'Retouche', icone: 'pinceau' },
    { cle: 'annoter', label: 'Annoter', long: 'Annoter', icone: 'crayon' },
    { cle: 'plus', label: 'Plus', long: 'Plus', icone: 'more' },
  ]
  const actif = $derived(ed.onglet === 'courbes' ? (large ? 'reglages' : 'plus') : ed.onglet)

  $effect(() => {
    ed.ouvrir().catch((e) => { notify.error(e, 'Impossible d’ouvrir cette photo dans l’éditeur.'); onclose() })
    return () => ed.detruire()
  })
  $effect(() => { if (large && (ed.onglet === 'plus' || ed.onglet === 'courbes')) ed.onglet = 'reglages' })
  $effect(() => fermableParRetour(() => void fermer()))

  async function fermer() {
    if (demande || ed.occupe) return
    if (ed.modifiee) {
      demande = true
      const oui = await confirmer({ titre: 'Abandonner la retouche ?', message: 'Les changements faits sur cette photo ne sont pas enregistrés.', action: 'Abandonner', destructif: true })
      demande = false
      if (!oui) return
    }
    onclose()
  }

  async function enregistrer() {
    const m = await ed.enregistrer()
    if (!m) return
    pellicule.placer(m)
    onclose()
  }

  async function retablir() {
    if (await confirmer({ titre: 'Revenir à l’original ?', message: 'Tous les réglages, retouches et annotations sont retirés. Tu peux encore annuler tant que tu n’as pas enregistré.', action: 'Revenir à l’original' })) { ed.r = {}; ed.format = null; ed.valider('Original') }
  }

  function copier() {
    pellicule.retoucheCopiee = copiable(ed.r)
    notify.ok('Retouche copiée. Sélectionne d’autres photos pour la coller.')
  }

  function touche(e: KeyboardEvent) {
    if (e.defaultPrevented) return
    if (e.key === 'Escape') { e.preventDefault(); void fermer() }
    else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z') { e.preventDefault(); ed.aller(ed.position + (e.shiftKey ? 1 : -1)) }
    else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'y') { e.preventDefault(); ed.aller(ed.position + 1) }
  }
</script>

<svelte:window bind:innerWidth={largeur} onbeforeunload={(e) => { if (ed.modifiee) e.preventDefault() }} />

{#snippet comparer()}
  <Bouton variante="contour" compact icone="comparer" aria-pressed={ed.avant} onpointerdown={() => (ed.avant = true)} onpointerup={() => (ed.avant = false)} onpointerleave={() => (ed.avant = false)}
    onkeydown={(e) => { if (e.key === ' ' || e.key === 'Enter') ed.avant = true }} onkeyup={() => (ed.avant = false)} onblur={() => (ed.avant = false)} oncontextmenu={(e) => e.preventDefault()}>Avant / après</Bouton>
{/snippet}

<div class="pel-ed" data-large={large ? '' : undefined} role="dialog" aria-modal="true" aria-label="Retoucher la photo" use:pieger tabindex="-1" onkeydown={touche}>
  <header class="pel-ed-barre">
    <BoutonIcone icone="x" label="Fermer" raccourci="Échap" onclick={fermer} />
    <h1 class="grow v-ell">Retoucher{#if large}<span>{media.name}</span>{/if}</h1>
    <BoutonIcone icone="annule" label="Annuler" raccourci="Ctrl+Z" disabled={!ed.peutAnnuler} onclick={() => ed.aller(ed.position - 1)} />
    <BoutonIcone icone="retablis" label="Rétablir" raccourci="Ctrl+Maj+Z" disabled={!ed.peutRetablir} onclick={() => ed.aller(ed.position + 1)} />
    {#if large}
      {@render comparer()}
      <Bouton variante="contour" compact icone="copie" disabled={!Object.keys(copiable(ed.r)).length} onclick={copier}>Copier la retouche</Bouton>
      <Bouton variante="contour" compact icone="telecharge" disabled={!ed.pret} occupe={ed.occupe === 'exporter'} onclick={() => ed.exporter()}>Exporter une copie</Bouton>
      <BoutonIcone icone="more" label="Autres actions" bind:element={plus} onclick={() => menuFrom(plus!, [...(pellicule.retoucheCopiee ? [{ label: 'Coller la retouche', run: () => ed.appliquer(pellicule.retoucheCopiee!, 'Retouche collée') }] : []), { label: 'Revenir à l’original', run: () => void retablir() }])} />
    {/if}
    <Bouton variante="rose" compact={large} disabled={!ed.modifiee || ed.occupe === 'exporter'} occupe={ed.occupe === 'enregistrer'} onclick={enregistrer}>Enregistrer</Bouton>
  </header>
  <nav class="pel-ed-nav" aria-label="Outils de retouche">
    {#each ONGLETS as o (o.cle)}
      {#if !large || o.cle !== 'plus'}<button type="button" aria-current={actif === o.cle ? 'page' : undefined} onclick={() => (ed.onglet = o.cle)}><Icon name={o.icone} size={20} />{large ? o.long : o.label}</button>{/if}
    {/each}
    {#if large}
      <Historique {ed} />
    {/if}
  </nav>
  <main class="pel-ed-centre">
    {#if !ed.pret}<Loader text="Ouverture de la photo" />{/if}
    <Scene {ed} />
  </main>
  <aside class="pel-ed-cote" aria-label="Réglages de l’outil">
    {#if ed.pret}<Panneau {ed} {large} oncopier={copier} onretablir={retablir} />{/if}
  </aside>
</div>
