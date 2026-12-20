<script lang="ts">
  import { Icon, Loader, duree } from '@plbls/ui-svelte'
  import type { Media } from './api'
  import PelliculeImage from './PelliculeImage.svelte'
  import { parJour, titreJour } from './vues'

  let { medias, choisis, suite = false, enCours = false, onouvrir, onchoisir, onplus }: {
    medias: Media[]
    choisis: Set<string>
    suite?: boolean
    enCours?: boolean
    onouvrir: (m: Media) => void
    onchoisir: (ids: string[], oui: boolean) => void
    onplus?: () => void
  } = $props()

  const jours = $derived(parJour(medias))
  const selection = $derived(choisis.size > 0)

  const fin = (el: HTMLElement) => {
    const o = new IntersectionObserver(([e]) => { if (e.isIntersecting) onplus?.() }, { root: el.closest('.pel-defile'), rootMargin: '1200px' })
    o.observe(el)
    return { destroy: () => o.disconnect() }
  }

  const cliquer = (e: MouseEvent, m: Media) => {
    if (selection || e.ctrlKey || e.metaKey) onchoisir([m.id], !choisis.has(m.id))
    else onouvrir(m)
  }
</script>

<div class="pel-grille">
  {#each jours as j (j.cle)}
    {@const tous = j.medias.every((m) => choisis.has(m.id))}
    <section class="pel-jour" data-cle={j.cle} aria-label={titreJour(j.cle)}>
      <header class="pel-jour-tete">
        <button type="button" class="pel-coche" class:on={tous} aria-pressed={tous} aria-label="Choisir tout ce jour" onclick={() => onchoisir(j.medias.map((m) => m.id), !tous)}><Icon name="ok" size={12} /></button>
        <h2>{titreJour(j.cle)}</h2>
      </header>
      <ul class="pel-tuiles">
        {#each j.medias as m (m.id)}
          {@const on = choisis.has(m.id)}
          <li class="pel-tuile" class:on>
            <button type="button" class="pel-tuile-ouvrir" aria-label={`${m.kind === 'video' ? 'Vidéo' : 'Photo'} ${m.name}`} onclick={(e) => cliquer(e, m)}>
              <PelliculeImage media={m} />
              {#if m.kind === 'video'}<span class="pel-badge"><Icon name="lecture" size={10} />{m.duration_ms ? duree(m.duration_ms / 1000) : ''}</span>{/if}
              {#if m.favorite}<span class="pel-fav" aria-label="Favori"><Icon name="coeurplein" size={14} /></span>{/if}
              {#if m.state === 'processing'}<span class="pel-traitement">Traitement…</span>{/if}
            </button>
            <button type="button" class="pel-coche pel-tuile-coche" class:on aria-pressed={on} aria-label={`Choisir ${m.name}`} onclick={() => onchoisir([m.id], !on)}><Icon name="ok" size={12} /></button>
          </li>
        {/each}
      </ul>
    </section>
  {/each}
  {#if suite}<div class="pel-suite" use:fin>{#if enCours}<Loader size="sm" />{/if}</div>{/if}
</div>
