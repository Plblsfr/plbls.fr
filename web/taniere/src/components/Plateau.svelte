<script lang="ts">
  import { duree, Icon } from '@plbls/ui-svelte'
  import { onMount, untrack } from 'svelte'
  import { amas, bulle, centre, ecarter, fil, placeTiroir, ranger, survoler, zoneDe, type Groupe, type Point, type Vol, type Zone } from '../lib/plateau'
  import LogoService from './LogoService.svelte'

  type Suivi = '' | 'cours' | 'fait' | 'rate'
  type Props = {
    services: { uuid: string; name: string }[]
    etapes: string[][]
    fige: boolean
    pris: string
    etat: (uuid: string) => Suivi
    etatEtape: (i: number) => Suivi
    temps: (uuid: string) => number | null
  }
  let { services, etapes = $bindable(), fige, pris = $bindable(), etat, etatEtape, temps }: Props = $props()

  let largeur = $state(0)
  let boite = $state<HTMLElement>()
  let zone = $state.raw<Zone>({ W: 0, H: 420, vert: false, tir: 110 })
  let groupes = $state.raw<Groupe[]>([])
  let vol = $state.raw<Vol | null>(null)
  let places = $state.raw<Record<string, Point>>({})
  let tenu = $state.raw<{ noms: string[]; x: number; y: number; dx: number; dy: number; x0: number; y0: number; id: number } | null>(null)
  let bouge = false
  let image = 0
  let pose = ''
  const vitesses: Record<string, Point> = {}
  const calme = matchMedia('(prefers-reduced-motion: reduce)')

  const montres = $derived(vol?.groupes ?? groupes)
  const hors = $derived(services.map((s) => s.uuid).filter((u) => !etapes.some((e) => e.includes(u))))
  const dessin = $derived(montres.map((g) => { const q = g.m.map((u) => places[u]).filter(Boolean); return { g, q, c: centre(q) } }).filter((d) => d.q.length))
  const resume = $derived(etapes.map((e, i) => `Étape ${i + 1} : ${e.map((u) => services.find((s) => s.uuid === u)?.name).join(', ')}`).join('. '))

  function cibles(): Record<string, Point> {
    const c: Record<string, Point> = {}
    for (const g of montres) amas(g.m.length, zone.vert).forEach((p, i) => { c[g.m[i]] = { x: g.x + p.x, y: g.y + p.y } })
    const enMain = vol && tenu ? tenu.noms : []
    hors.filter((u) => !enMain.includes(u)).forEach((u, i) => { c[u] = placeTiroir(i, zone) })
    if (tenu && vol) { const t = tenu; amas(enMain.length, zone.vert).forEach((p, i) => { c[enMain[i]] = { x: t.x + p.x, y: t.y + p.y } }) }
    return c
  }
  function avancer() {
    const but = cibles()
    const suite: Record<string, Point> = {}
    let reste = 0
    for (const [u, c] of Object.entries(but)) {
      const p = places[u]
      if (!p || calme.matches || (vol && tenu?.noms.includes(u))) { suite[u] = c; vitesses[u] = { x: 0, y: 0 }; continue }
      const v = (vitesses[u] ??= { x: 0, y: 0 })
      v.x = (v.x + (c.x - p.x) * 0.13) * 0.72
      v.y = (v.y + (c.y - p.y) * 0.13) * 0.72
      suite[u] = { x: p.x + v.x, y: p.y + v.y }
      reste = Math.max(reste, Math.abs(v.x) + Math.abs(v.y) + Math.abs(c.x - p.x) + Math.abs(c.y - p.y))
    }
    places = suite
    if (reste > 0.4) animer()
  }
  function animer() { cancelAnimationFrame(image); image = requestAnimationFrame(avancer) }

  $effect(() => {
    const W = largeur
    const e = etapes
    const n = hors.length
    if (!W) return
    untrack(() => {
      const avant = zone
      zone = zoneDe(W, e, n)
      const cle = JSON.stringify(e)
      if (cle !== pose || avant.W !== W) groupes = ranger(e, zone)
      else if (avant.H !== zone.H) groupes = ecarter(groupes.map((g) => ({ ...g })), zone)
      pose = cle
      animer()
    })
  })
  onMount(() => () => cancelAnimationFrame(image))

  function point(e: PointerEvent): Point { const b = boite!.getBoundingClientRect(); return { x: e.clientX - b.left, y: e.clientY - b.top } }
  function saisirJeton(e: PointerEvent, noms: string[], c: Point | undefined) {
    bouge = false
    if (fige || e.button || !c || tenu) return
    const p = point(e)
    tenu = { noms: [...noms], x: c.x, y: c.y, dx: c.x - p.x, dy: c.y - p.y, x0: p.x, y0: p.y, id: e.pointerId }
  }
  function glisser(e: PointerEvent) {
    if (!tenu || tenu.id !== e.pointerId) return
    const p = point(e)
    if (!bouge && Math.hypot(p.x - tenu.x0, p.y - tenu.y0) < 6) return
    bouge = true
    tenu = { ...tenu, x: Math.min(zone.W - 30, Math.max(30, p.x + tenu.dx)), y: Math.min(zone.H + zone.tir - 30, Math.max(34, p.y + tenu.dy)) }
    vol = survoler(groupes, tenu, zone)
    animer()
  }
  function lacher(e: PointerEvent) {
    if (!tenu || tenu.id !== e.pointerId) return
    const v = vol
    tenu = vol = null
    if (v && e.type !== 'pointercancel') {
      groupes = v.groupes
      etapes = v.groupes.map((g) => g.m)
      pose = JSON.stringify(etapes)
      pris = ''
    }
    animer()
  }
  function choisir(e: MouseEvent, u: string) {
    if (bouge && e.detail) bouge = false
    else if (!fige) pris = pris === u ? '' : u
  }
</script>

<svelte:window onpointermove={glisser} onpointerup={lacher} onpointercancel={lacher} />
<div class="ad-plateau" class:fige class:haut={zone.vert} class:vers-tiroir={vol?.hors} style:height="{zone.H + zone.tir}px" style:--tir="{zone.tir}px" role="group" aria-label="Les services à déployer. {resume}" bind:this={boite} bind:clientWidth={largeur}>
  <svg class="ad-fils" aria-hidden="true">
    {#each dessin as d, i}{#if i}
      <path class="li" d={fil(dessin[i - 1].c, d.c, zone.vert)}></path>
      <path class="lu {etatEtape(i)}" pathLength="1" d={fil(dessin[i - 1].c, d.c, zone.vert)}></path>
    {/if}{/each}
    {#each dessin as d, i}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <path class="bu {etatEtape(i)}" class:vise={vol?.vise === d.g} d={bulle(d.q)} onpointerdown={(e) => { e.preventDefault(); saisirJeton(e, d.g.m, d.g) }}></path>
    {/each}
    {#each dessin as d, i}{@const h = d.q.reduce((m, p) => (p.y < m.y ? p : m))}
      <g class="no" transform="translate({(h.x - 34).toFixed(1)} {(h.y - 34).toFixed(1)})"><circle r="14"></circle><text text-anchor="middle" y="5">{i + 1}</text></g>
    {/each}
  </svg>
  <div class="ad-tiroir"><b>Pas cette fois</b><span>{hors.length ? 'Ils restent comme ils sont.' : 'Pose ici ce que tu veux laisser tranquille.'}</span></div>
  {#each services as s, i (s.uuid)}
    {@const p = places[s.uuid]}
    {@const suivi = etat(s.uuid)}
    {@const secondes = temps(s.uuid)}
    {@const passe = secondes == null ? '' : duree(secondes)}
    <button class="med {suivi}" class:pris={pris === s.uuid} class:tenu={!!vol && tenu?.noms.includes(s.uuid)} style:transform="translate({p?.x.toFixed(1) ?? 0}px, {p?.y.toFixed(1) ?? 0}px)" style:visibility={p ? undefined : 'hidden'} aria-pressed={pris === s.uuid} style:--i={i} aria-label="{s.name}{passe && `, ${passe}`}" title={s.name} onpointerdown={(e) => saisirJeton(e, [s.uuid], p)} onclick={(e) => choisir(e, s.uuid)}>
      <span class="rd">
        <svg class="an" viewBox="0 0 64 64" aria-hidden="true"><circle cx="32" cy="32" r="30" pathLength="1"></circle></svg>
        <LogoService nom={s.name} />
        {#if suivi === 'fait' || suivi === 'rate'}<em><Icon name={suivi === 'fait' ? 'ok' : 'x'} size={14} /></em>{/if}
      </span>
      <small>{s.name}{#if passe}<time>{passe}</time>{/if}</small>
    </button>
  {/each}
</div>
