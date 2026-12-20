<script lang="ts">
  import { Alerte, Bouton, BoutonIcone, EtatVide, Icon, Loader, confirmer, pluriel } from '@plbls/ui-svelte'
  import { SvelteSet } from 'svelte/reactivity'
  import { hrefs, router } from '../../lib/route.svelte'
  import { notify } from '../../lib/ui'
  import type { PersonneVue } from './api'
  import { analyseur } from './analyseur.svelte'
  import PelliculeAnalyse from './PelliculeAnalyse.svelte'
  import PelliculeVisage from './PelliculeVisage.svelte'
  import { pellicule } from './pellicule.svelte'

  const choisis = new SvelteSet<string>()
  const selection = $derived((pellicule.personnes ?? []).filter((p) => choisis.has(p.id)))
  let occupe = $state(false)
  let cachees = $state(false)

  $effect(() => { if (!pellicule.personnes) void pellicule.chargerPersonnes() })
  $effect(() => { if (!analyseur.enCours && analyseur.restants === 0) void pellicule.chargerPersonnes() })
  $effect(() => { if (cachees && !pellicule.personnesCachees) void pellicule.chargerCachees().catch((e) => notify.fail(e.message)) })

  const nom = (p: PersonneVue) => p.name ?? 'Sans nom'
  const basculer = (p: PersonneVue) => { if (choisis.has(p.id)) choisis.delete(p.id); else choisis.add(p.id) }

  async function agir(travail: () => Promise<unknown>) {
    occupe = true
    try { await travail(); choisis.clear() } catch (e) { notify.fail(e instanceof Error ? e.message : 'Action impossible.') } finally { occupe = false }
  }

  async function reunir() {
    const n = selection.length
    if (!(await confirmer({ titre: `Réunir ${n} personnes en une seule ?`, message: 'Leurs photos sont regroupées sous une seule personne, celle qui a un nom ou le plus de photos. Les prochains visages reconnus la rejoignent.', action: 'Réunir' }))) return
    await agir(async () => { const g = await pellicule.reunir(selection); notify.ok(`Réunies sous « ${nom(g)} »`) })
  }

  async function ignorer() {
    const n = selection.length
    if (!(await confirmer({ titre: n > 1 ? `Ignorer ${n} personnes ?` : `Ignorer « ${nom(selection[0])} » ?`, message: 'Elles disparaissent de Personnes, leurs photos restent. Tu peux les rétablir depuis « Personnes ignorées ».', action: 'Ignorer' }))) return
    await agir(async () => { for (const p of selection) await pellicule.masquer(p, true) })
  }
</script>

{#if selection.length}
  <div class="pel-personnes-barre" role="toolbar" aria-label="Personnes choisies">
    <BoutonIcone icone="x" label="Annuler la sélection" onclick={() => choisis.clear()} />
    <span class="grow">{pluriel(selection.length, 'personne choisie', 'personnes choisies')}</span>
    {#if selection.length > 1}
      <Bouton compact variante="contour" onclick={() => router.go(hrefs.pellicule('personnes', selection.map((p) => p.id).join(',')))}>Photos ensemble</Bouton>
      <Bouton compact occupe={occupe} onclick={reunir}>Réunir</Bouton>
    {/if}
    <Bouton compact variante="contour" occupe={occupe} onclick={ignorer}>Ignorer</Bouton>
  </div>
{/if}

<section class="pel-page">
  <PelliculeAnalyse />
  {#if pellicule.erreurPersonnes}
    <Alerte ton="danger">{pellicule.erreurPersonnes}{#snippet action()}<Bouton variante="lien" compact onclick={() => pellicule.chargerPersonnes()}>Réessayer</Bouton>{/snippet}</Alerte>
  {:else if !pellicule.personnes}
    <Loader text="Chargement" />
  {:else if !pellicule.personnes.length}
    <EtatVide icone="gens" titre="Aucun visage regroupé pour l’instant" texte="Les visages sont reconnus sur ton appareil, dans l’app Estompe pour Windows ou Android. Une personne apparaît dès qu’elle est sur deux photos." />
  {:else}
    {#if !selection.length}<p class="v-note">Coche plusieurs personnes pour les réunir, voir leurs photos ensemble ou les ignorer.</p>{/if}
    <ul class="pel-personnes">
      {#each pellicule.personnes as p (p.id)}
        {@const on = choisis.has(p.id)}
        <li class="pel-personne-case" class:on>
          <a class="pel-personne" href={hrefs.pellicule('personnes', p.id)} onclick={(e) => { if (selection.length) { e.preventDefault(); basculer(p) } }}>
            <PelliculeVisage id={p.cover_id} box={p.cover_box} />
            <strong class="v-ell">{nom(p)}</strong>
            <small>{pluriel(p.count, 'élément')}</small>
          </a>
          <button type="button" class="pel-coche pel-personne-coche" class:on aria-pressed={on} aria-label={`Choisir ${nom(p)}`} onclick={() => basculer(p)}><Icon name="ok" size={12} /></button>
        </li>
      {/each}
    </ul>
  {/if}
  <Bouton variante="lien" compact onclick={() => (cachees = !cachees)}>{cachees ? 'Masquer les personnes ignorées' : 'Personnes ignorées'}</Bouton>
  {#if cachees}
    {#if !pellicule.personnesCachees}
      <Loader size="sm" />
    {:else if !pellicule.personnesCachees.length}
      <p class="v-note">Aucune personne ignorée.</p>
    {:else}
      <ul class="pel-personnes pel-personnes-cachees" aria-label="Personnes ignorées">
        {#each pellicule.personnesCachees as p (p.id)}
          <li class="pel-personne">
            <PelliculeVisage id={p.cover_id} box={p.cover_box} />
            <strong class="v-ell">{nom(p)}</strong>
            <Bouton compact variante="contour" onclick={() => pellicule.masquer(p, false).catch((e) => notify.fail(e.message))}>Rétablir</Bouton>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</section>
