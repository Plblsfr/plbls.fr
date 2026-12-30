<script lang="ts">
  import { Attente, Bouton, BoutonIcone, EtatVide, Icon, confirmer, pluriel } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import { MediaQuery, SvelteSet } from 'svelte/reactivity'
  import { platform } from '../../socle/lib/platform'
  import { router } from '../../socle/lib/route.svelte'
  import { hrefPellicule } from './vues'
  import { notify } from '../../socle/lib/ui'
  import { message, type PersonneVue } from './api'
  import { analyseur } from './analyseur.svelte'
  import PelliculeAnalyse from './PelliculeAnalyse.svelte'
  import PelliculeGestes, { type Geste } from './PelliculeGestes.svelte'
  import PelliculeVisage from './PelliculeVisage.svelte'
  import { pellicule } from './pellicule.svelte'

  const choisis = new SvelteSet<string>()
  const selection = $derived((pellicule.personnes ?? []).filter((p) => choisis.has(p.id)))
  let occupe = $state(false)
  let cachees = $state(false)
  const telephone = new MediaQuery('max-width: 720px')
  const Telechargements = /Android|Windows/.test(navigator.userAgent) ? platform.slots.login : undefined

  $effect(() => { if (!pellicule.personnes) untrack(() => void pellicule.chargerPersonnes()) })
  $effect(() => { if (!analyseur.enCours && analyseur.restants === 0) void pellicule.chargerPersonnes() })
  $effect(() => { if (cachees && !pellicule.personnesCachees) untrack(() => void pellicule.chargerCachees()) })

  const nom = (p: PersonneVue) => p.name ?? 'Sans nom'
  const basculer = (p: PersonneVue) => { if (choisis.has(p.id)) choisis.delete(p.id); else choisis.add(p.id) }

  const gestes = $derived.by((): Geste[] => {
    if (!selection.length) return []
    const r: Geste[] = selection.length > 1 ? [
      { icone: 'gens', nom: 'Réunir', texte: 'plein', off: occupe, run: () => void reunir() },
      { icone: 'image', nom: 'Voir ensemble', texte: 'contour', run: () => router.go(hrefPellicule('personnes', selection.map((p) => p.id).join(','))) },
    ] : []
    r.push({ icone: 'interdit', nom: 'Ignorer', texte: 'contour', off: occupe, run: () => void ignorer() })
    return r
  })

  async function agir(travail: () => Promise<unknown>) {
    occupe = true
    try { await travail(); choisis.clear() } catch (e) { notify.fail(message(e, e instanceof Error ? e.message : 'Action impossible.')) } finally { occupe = false }
  }

  async function reunir() {
    const n = selection.length
    if (!(await confirmer({ titre: `Réunir ${n} personnes en une seule ?`, message: 'Leurs photos sont regroupées sous une seule personne, celle qui a un nom ou le plus de photos. Les prochains visages reconnus la rejoignent.', action: 'Réunir' }))) return
    await agir(async () => { const g = await pellicule.reunir(selection); notify.ok(`Réunies sous « ${nom(g)} »`) })
  }

  async function ignorer() {
    const n = selection.length
    const liste = [...selection]
    await agir(async () => {
      for (const p of liste) await pellicule.masquer(p, true)
      notify.annulable(n > 1 ? `${n} personnes ignorées. Leurs photos restent.` : `« ${nom(liste[0])} » ignorée. Ses photos restent.`, async () => { for (const p of liste) await pellicule.masquer(p, false) })
    })
  }
</script>

<svelte:window onkeydown={(e) => { if (e.key === 'Escape' && !e.defaultPrevented) choisis.clear() }} />

{#if selection.length}
  <div class="pel-personnes-barre" role="toolbar" aria-label="Personnes choisies">
    <BoutonIcone icone="x" label="Annuler la sélection" onclick={() => choisis.clear()} />
    <span class="grow">{pluriel(selection.length, 'personne choisie', 'personnes choisies')}</span>
    {#if !telephone.current}
      {#each gestes as g (g.icone)}<Bouton compact variante={g.texte} disabled={g.off} onclick={(e) => g.run(e.currentTarget as HTMLButtonElement)}>{g.nom}</Bouton>{/each}
    {/if}
  </div>
{/if}

<section class="pel-page">
  {#if analyseur.disponible || pellicule.personnes?.length}<PelliculeAnalyse />{/if}
  {#if !pellicule.personnes}
    <Attente titre="Les personnes ne s’affichent pas" texte="Lecture des personnes…" erreur={pellicule.erreurPersonnes} reessayer={() => pellicule.chargerPersonnes()} />
  {:else if !pellicule.personnes.length}
    <EtatVide icone="gens" titre="Aucun visage regroupé pour l’instant" texte={`Les visages sont reconnus sur ton appareil${analyseur.disponible ? '' : ', par l’application Plbls pour Windows ou Android'}. Une personne apparaît dès qu’elle est sur deux photos.`}>
      {#snippet action()}{#if !analyseur.disponible && Telechargements}<Telechargements />{/if}{/snippet}
    </EtatVide>
  {:else}
    {#if !selection.length}<p class="v-note">Coche plusieurs personnes pour les réunir, voir leurs photos ensemble ou les ignorer.</p>{/if}
    <ul class="pel-personnes">
      {#each pellicule.personnes as p (p.id)}
        {@const on = choisis.has(p.id)}
        <li class="pel-personne-case" class:on>
          <a class="pel-personne" href={hrefPellicule('personnes', p.id)} onclick={(e) => { if (selection.length) { e.preventDefault(); basculer(p) } }}>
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
      <Attente erreur={pellicule.erreurCachees} reessayer={() => pellicule.chargerCachees()} />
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
{#if telephone.current && gestes.length}<PelliculeGestes {gestes} label="Actions sur les personnes choisies" />{/if}
