<script lang="ts">
  import { Icon, Loader, duree } from '@plbls/ui-svelte'
  import type { Media } from './api'
  import PelliculeImage from './PelliculeImage.svelte'
  import { enBlocs, jourCourt, parJour, parMois, plage, titreJour } from './vues'

  let { medias, choisis, suite = false, enCours = false, onouvrir, onchoisir, onplus }: {
    medias: Media[]
    choisis: Set<string>
    suite?: boolean
    enCours?: boolean
    onouvrir: (m: Media) => void
    onchoisir: (ids: string[], oui: boolean) => void
    onplus?: () => void
  } = $props()

  const mois = $derived(parMois(parJour(medias)))
  const ordre = $derived(medias.map((m) => m.id))
  const selection = $derived(choisis.size > 0)
  let ancre = $state<string | null>(null)
  let glisse: { depuis: string; oui: boolean; avant: Set<string> } | null = null
  let minuterie: ReturnType<typeof setTimeout> | undefined
  let appuiLong = false

  const fin = (el: HTMLElement) => {
    const o = new IntersectionObserver(([e]) => { if (e.isIntersecting) onplus?.() }, { root: el.closest('.pel-defile'), rootMargin: '1200px' })
    o.observe(el)
    return { destroy: () => o.disconnect() }
  }

  const tous = (ms: Media[]) => ms.every((m) => choisis.has(m.id))
  const deMois = (g: (typeof mois)[number]) => g.jours.flatMap((j) => j.medias)

  function basculer(m: Media, e: MouseEvent | KeyboardEvent) {
    if (e.shiftKey && ancre) onchoisir(plage(ordre, ancre, m.id), true)
    else onchoisir([m.id], !choisis.has(m.id))
    ancre = m.id
  }

  const finDAppuiLong = () => {
    const oui = appuiLong
    appuiLong = false
    return oui
  }

  const cliquer = (e: MouseEvent, m: Media) => {
    if (finDAppuiLong()) return
    if (selection || e.ctrlKey || e.metaKey || e.shiftKey) basculer(m, e)
    else onouvrir(m)
  }

  function appuyer(e: PointerEvent, m: Media) {
    if (e.pointerType === 'mouse') return
    clearTimeout(minuterie)
    minuterie = setTimeout(() => {
      appuiLong = true
      const oui = !choisis.has(m.id)
      glisse = { depuis: m.id, oui, avant: new Set(choisis) }
      onchoisir([m.id], oui)
      ancre = m.id
      navigator.vibrate?.(20)
    }, 450)
  }

  function bouger(e: PointerEvent) {
    if (!glisse) { clearTimeout(minuterie); return }
    const id = (document.elementFromPoint(e.clientX, e.clientY)?.closest('[data-id]') as HTMLElement | null)?.dataset.id
    if (!id) return
    const dans = new Set(plage(ordre, glisse.depuis, id))
    const g = glisse
    onchoisir(ordre.filter((x) => dans.has(x)), g.oui)
    onchoisir(ordre.filter((x) => !dans.has(x) && choisis.has(x) !== g.avant.has(x)), !g.oui)
  }

  function lacher() {
    clearTimeout(minuterie)
    glisse = null
  }

  const bloquerDefilement = (el: HTMLElement) => {
    const f = (e: TouchEvent) => { if (glisse) e.preventDefault() }
    el.addEventListener('touchmove', f, { passive: false })
    return { destroy: () => el.removeEventListener('touchmove', f) }
  }
</script>

<svelte:window onpointerdowncapture={finDAppuiLong} onpointerup={lacher} onpointercancel={lacher} />

{#snippet coche(medias: Media[], label: string)}
  {@const tout = tous(medias)}
  <button type="button" class="pel-coche" class:on={tout} aria-pressed={tout} aria-label={label} onclick={() => onchoisir(medias.map((m) => m.id), !tout)}><Icon name="ok" size={12} /></button>
{/snippet}

{#snippet tuile(m: Media)}
  {@const on = choisis.has(m.id)}
  <div class="pel-tuile" class:on data-id={m.id}>
    <button type="button" class="pel-tuile-ouvrir" aria-label={`${m.kind === 'video' ? 'Vidéo' : 'Photo'} ${m.name}`} onclick={(e) => cliquer(e, m)} onpointerdown={(e) => appuyer(e, m)} oncontextmenu={(e) => e.preventDefault()}>
      <PelliculeImage media={m} />
      {#if m.kind === 'video'}<span class="pel-badge"><Icon name="lecture" size={10} />{m.duration_ms ? duree(m.duration_ms / 1000) : ''}</span>{/if}
      {#if m.favorite}<span class="pel-fav" aria-label="Favori"><Icon name="coeurplein" size={14} /></span>{/if}
      {#if m.state === 'processing'}<span class="pel-traitement">Traitement…</span>{/if}
    </button>
    <button type="button" class="pel-coche pel-tuile-coche" class:on aria-pressed={on} aria-label={`Choisir ${m.name}`} onclick={(e) => { if (!finDAppuiLong()) basculer(m, e) }}><Icon name="ok" size={12} /></button>
  </div>
{/snippet}

<div class="pel-grille" use:bloquerDefilement onpointermove={bouger} role="presentation">
  {#each mois as g (g.cle)}
    <section class="pel-mois" aria-label={g.titre}>
      <header class="pel-mois-tete">
        <h2>{g.titre}</h2>
        {@render coche(deMois(g), `Choisir tout ${g.titre}`)}
      </header>
      {#each enBlocs(g.jours) as b (b.jours[0].cle)}
        {#if b.court}
          <ul class="pel-tuiles pel-courts">
            {#each b.jours as j (j.cle)}
              {#each j.medias as m, k (m.id)}
                <li class:pel-jour={k === 0} data-cle={k === 0 ? j.cle : undefined}>
                  <div class="pel-date">
                    {#if k === 0}<h3 title={titreJour(j.cle)}>{jourCourt(j.cle)}</h3>{@render coche(j.medias, 'Choisir tout ce jour')}{/if}
                  </div>
                  {@render tuile(m)}
                </li>
              {/each}
            {/each}
          </ul>
        {:else}
          {@const j = b.jours[0]}
          <section class="pel-jour" data-cle={j.cle} aria-label={titreJour(j.cle)}>
            <header class="pel-jour-tete">
              <h3>{titreJour(j.cle)}</h3>
              {@render coche(j.medias, 'Choisir tout ce jour')}
            </header>
            <ul class="pel-tuiles">
              {#each j.medias as m (m.id)}<li>{@render tuile(m)}</li>{/each}
            </ul>
          </section>
        {/if}
      {/each}
    </section>
  {/each}
  {#if suite}<div class="pel-suite" use:fin>{#if enCours}<Loader size="sm" />{/if}</div>{/if}
</div>
