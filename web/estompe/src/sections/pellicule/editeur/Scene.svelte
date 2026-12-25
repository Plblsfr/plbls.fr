<script lang="ts">
  import { saisir as demander } from '@plbls/ui-svelte'
  import { tailleSortie } from './atelier'
  import type { Editeur } from './editeur.svelte'
  import { CADRE_PLEIN, matriceSortie, projeter, tailleTournee, type Cadre, type Note, type Point, type Retouche, type Trait } from './modele'
  import { annoter, echelleSortie, versSortie } from './rendu'

  let { ed }: { ed: Editeur } = $props()

  type Mode = 'move' | 'nw' | 'ne' | 'sw' | 'se'
  const COINS = ['nw', 'ne', 'sw', 'se'] as const
  const MIN = 0.05

  let l = $state(1)
  let h = $state(1)
  let zone = $state<HTMLElement>()
  let calque = $state<HTMLCanvasElement>()
  let brouillon = $state.raw<Note | null>(null)
  let curseur = $state.raw<Point | null>(null)
  let prise: { mode: Mode; x: number; y: number; depart: Cadre } | null = null
  let deplace: { i: number; de: Point; bouge: boolean } | null = null

  const plein = $derived(ed.onglet === 'recadrer')
  const vue = $derived.by((): Retouche => {
    if (!ed.avant) return ed.r
    const { crop, turn, flip, straighten, tiltX, tiltY } = ed.r
    return { crop, turn, flip, straighten, tiltX, tiltY }
  })
  const cadre = $derived(ed.r.crop ?? CADRE_PLEIN)
  const taille = $derived.by((): Point => {
    const [a, b] = plein ? tailleTournee(ed.r, ed.largeur, ed.hauteur) : tailleSortie(ed.r, ed.largeur, ed.hauteur)
    const k = Math.min(l / a, h / b)
    return [Math.max(1, a * k), Math.max(1, b * k)]
  })
  const dpr = Math.min(2, typeof devicePixelRatio === 'number' ? devicePixelRatio : 1)
  const sortie = $derived(matriceSortie(ed.r, ed.largeur, ed.hauteur, plein))
  const echelle = $derived(echelleSortie(sortie, ed.largeur, ed.hauteur, taille[0], taille[1]))
  const peint = $derived(ed.onglet === 'retouche')
  const annote = $derived(ed.onglet === 'annoter')
  const rayon = $derived(6 + ed.taille * 0.6)

  $effect(() => { if (ed.pret) void ed.peindre(vue, taille[0] * dpr, taille[1] * dpr, plein) })

  $effect(() => {
    const ctx = calque?.getContext('2d')
    if (!ctx) return
    ctx.canvas.width = Math.round(taille[0] * dpr)
    ctx.canvas.height = Math.round(taille[1] * dpr)
    if (!ed.avant) annoter(ctx, [...(ed.r.notes ?? []), ...(brouillon && annote ? [brouillon] : [])], sortie, ed.largeur, ed.hauteur)
    if (brouillon && peint) {
      ctx.globalAlpha = 0.55
      annoter(ctx, [brouillon], sortie, ed.largeur, ed.hauteur)
    }
  })

  const poser = (el: HTMLElement) => { const c = ed.atelier!.rendu.toile; el.prepend(c); return { destroy: () => c.remove() } }
  const borne = (v: number, a: number, b: number) => Math.min(b, Math.max(a, v))
  const local = (e: PointerEvent): Point => { const b = zone!.getBoundingClientRect(); return [e.clientX - b.left, e.clientY - b.top] }
  const versImage = ([x, y]: Point): Point => projeter(sortie, [x / taille[0], y / taille[1]])

  function noteSous(p: Point): number {
    const vers = versSortie(sortie, taille[0], taille[1])
    return (ed.r.notes ?? []).findLastIndex((n) => {
      const pts = n.points.map(vers)
      const t = n.size * echelle
      if (n.tool === 'text') {
        const lignes = (n.text ?? '').split('\n')
        return Math.abs(p[0] - pts[0][0]) < Math.max(20, (Math.max(...lignes.map((s) => s.length)) * t) / 3.4) && Math.abs(p[1] - pts[0][1]) < Math.max(20, t * 0.7 * lignes.length)
      }
      return pts.some((a, i) => {
        const b = pts[Math.min(i + 1, pts.length - 1)]
        const dx = b[0] - a[0], dy = b[1] - a[1]
        const s = borne(((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy || 1), 0, 1)
        return Math.hypot(a[0] + s * dx - p[0], a[1] + s * dy - p[1]) < t / 2 + 12
      })
    })
  }

  function gommerNote(p: Point) {
    const i = noteSous(p)
    if (i >= 0) ed.regler({ notes: ed.r.notes!.filter((_, k) => k !== i) })
  }

  async function ecrire(i: number, p: Point) {
    const ancienne = ed.r.notes?.[i]
    const texte = (await demander({ titre: ancienne ? 'Modifier le texte' : 'Ajouter un texte', action: 'Valider', saisie: { label: 'Texte', valeur: ancienne?.text ?? '' } }))?.trim()
    if (texte === undefined) return
    const notes = [...(ed.r.notes ?? [])]
    if (ancienne) { if (texte) notes[i] = { ...ancienne, text: texte }; else notes.splice(i, 1) } else if (texte) notes.push({ tool: 'text', color: ed.couleur, size: (14 + ed.epaisseur * 0.6) / echelle, points: [p], text: texte })
    ed.faire('Texte', { notes })
  }

  function appuyer(e: PointerEvent) {
    if (!ed.pret || !e.isPrimary || (e.pointerType === 'mouse' && e.button !== 0)) return
    const p = local(e)
    zone!.setPointerCapture(e.pointerId)
    if (peint) brouillon = { tool: 'pen', color: '#f6c6d6', size: (rayon * 2) / echelle, points: [versImage(p)] }
    else if (annote && ed.outilNote === 'erase') { deplace = { i: -1, de: p, bouge: true }; gommerNote(p) }
    else if (annote && ed.outilNote === 'text') {
      const i = noteSous(p)
      deplace = { i: ed.r.notes?.[i]?.tool === 'text' ? i : -1, de: p, bouge: false }
    } else if (annote) brouillon = { tool: ed.outilNote as Note['tool'], color: ed.couleur, size: ((2 + ed.epaisseur * 0.16) * (ed.outilNote === 'highlight' ? 4 : 1)) / echelle, points: [versImage(p)] }
    else if (!plein) ed.avant = true
  }

  function bouger(e: PointerEvent) {
    if (prise) return recadrer(e)
    const p = local(e)
    if (peint) curseur = p
    if (brouillon) {
      const q = versImage(p)
      if (brouillon.tool === 'arrow') brouillon = { ...brouillon, points: [brouillon.points[0], q] }
      else {
        const d = brouillon.points[brouillon.points.length - 1]
        if (Math.hypot(q[0] - d[0], q[1] - d[1]) * echelle > 2) brouillon = { ...brouillon, points: [...brouillon.points, q] }
      }
    } else if (deplace && ed.outilNote === 'erase') gommerNote(p)
    else if (deplace && deplace.i >= 0 && (deplace.bouge || Math.hypot(p[0] - deplace.de[0], p[1] - deplace.de[1]) > 5)) {
      deplace.bouge = true
      const i = deplace.i
      ed.regler({ notes: ed.r.notes!.map((n, k) => (k === i ? { ...n, points: [versImage(p)] } : n)) })
    }
  }

  function lacher(e: PointerEvent) {
    ed.avant = false
    if (prise) { prise = null; ed.valider('Recadrage'); return }
    const b = brouillon, d = deplace
    brouillon = null
    deplace = null
    if (e.pointerType !== 'mouse') curseur = null
    if (e.type === 'pointercancel') return
    if (b && peint) {
      const outil = ed.outil
      const trait: Trait = { tool: outil, size: b.size, soft: ed.douceur, points: b.points }
      const defaut = outil === 'erase' ? null : { light: 40, color: 50, blur: 70, sharp: 60 }[outil]
      ed.faire({ erase: 'Détail effacé', light: 'Pinceau lumière', color: 'Pinceau couleur', blur: 'Pinceau flou', sharp: 'Pinceau netteté' }[outil], { strokes: [...(ed.r.strokes ?? []), trait], ...(outil !== 'erase' && ed.r.local?.[outil] === undefined ? { local: { ...ed.r.local, [outil]: defaut } } : {}) })
    } else if (b) {
      if (b.tool === 'arrow' && b.points.length < 2) return
      ed.faire({ pen: 'Stylo', highlight: 'Surligneur', arrow: 'Flèche', text: 'Texte' }[b.tool], { notes: [...(ed.r.notes ?? []), b] })
    } else if (d && ed.outilNote === 'erase') ed.valider('Annotation effacée')
    else if (d?.bouge) ed.valider('Texte déplacé')
    else if (d) void ecrire(d.i, versImage(d.de))
  }

  function saisir(e: PointerEvent, mode: Mode) {
    e.stopPropagation()
    prise = { mode, x: e.clientX, y: e.clientY, depart: [...cadre] }
    zone?.setPointerCapture(e.pointerId)
  }

  function recadrer(e: PointerEvent) {
    const { mode, depart, ...o } = prise!
    const dx = (e.clientX - o.x) / taille[0], dy = (e.clientY - o.y) / taille[1]
    const [x, y, a, b] = depart
    if (mode === 'move') return ed.regler({ crop: [borne(x + dx, 0, 1 - a), borne(y + dy, 0, 1 - b), a, b] })
    const ouest = mode.includes('w'), nord = mode.includes('n')
    const maxL = ouest ? x + a : 1 - x, maxH = nord ? y + b : 1 - y
    let nl = borne(a + (ouest ? -dx : dx), MIN, maxL), nh = borne(b + (nord ? -dy : dy), MIN, maxH)
    if (ed.format) {
      const [W, H] = tailleTournee(ed.r, ed.largeur, ed.hauteur)
      const k = (ed.format * H) / W
      nl = Math.min(Math.max(nl, nh * k), maxL, maxH * k)
      nh = nl / k
    }
    ed.regler({ crop: [ouest ? x + a - nl : x, nord ? y + b - nh : y, nl, nh] })
  }

  function clavier(e: KeyboardEvent) {
    const d = { ArrowLeft: [-0.01, 0], ArrowRight: [0.01, 0], ArrowUp: [0, -0.01], ArrowDown: [0, 0.01] }[e.key]
    if (!d) return
    e.preventDefault()
    const [x, y, a, b] = cadre
    if (!e.shiftKey) ed.regler({ crop: [borne(x + d[0], 0, 1 - a), borne(y + d[1], 0, 1 - b), a, b] })
    else if (ed.format) {
      const k = 1 + (d[0] + d[1]) * 2
      const f = borne(k, MIN / Math.min(a, b), Math.min((1 - x) / a, (1 - y) / b))
      ed.regler({ crop: [x, y, a * f, b * f] })
    } else ed.regler({ crop: [x, y, borne(a + d[0], MIN, 1 - x), borne(b + d[1], MIN, 1 - y)] })
    ed.valider('Recadrage')
  }
</script>

<div class="pel-ed-scene">
  <div class="pel-ed-cadrage" bind:clientWidth={l} bind:clientHeight={h}>
    <div class="pel-ed-zone" class:pel-ed-croix={peint || annote} role="presentation" bind:this={zone} style:width="{taille[0]}px" style:height="{taille[1]}px"
      onpointerdown={appuyer} onpointermove={bouger} onpointerup={lacher} onpointercancel={lacher} onpointerleave={() => (curseur = null)}>
      {#if ed.pret}
        <div class="pel-ed-toile" role="img" aria-label="Aperçu de la retouche" use:poser></div>
        <canvas class="pel-ed-calque" bind:this={calque} aria-hidden="true"></canvas>
      {/if}
      {#if ed.pret && plein}
        <button type="button" class="pel-ed-cadre" aria-label="Cadre : flèches pour déplacer, Maj et flèches pour redimensionner" onkeydown={clavier} onpointerdown={(e) => saisir(e, 'move')}
          style:left="{cadre[0] * 100}%" style:top="{cadre[1] * 100}%" style:width="{cadre[2] * 100}%" style:height="{cadre[3] * 100}%">
          {#each COINS as c (c)}<span class="pel-ed-coin pel-ed-{c}" aria-hidden="true" onpointerdown={(e) => saisir(e, c)}></span>{/each}
        </button>
      {/if}
      {#if peint && curseur}<span class="pel-ed-pinceau" style:left="{curseur[0]}px" style:top="{curseur[1]}px" style:width="{rayon * 2}px"></span>{/if}
      {#if ed.avant}<span class="pel-ed-bulle">Avant</span>
      {:else if ed.calcul}<span class="pel-ed-bulle" role="status">Calcul en cours…</span>
      {:else if peint}<span class="pel-ed-bulle">{ed.outil === 'erase' ? 'Peins sur ce qu’il faut effacer' : 'Peins sur la zone à retoucher'}</span>
      {:else if annote && ed.outilNote === 'text'}<span class="pel-ed-bulle">Appuie où écrire</span>{/if}
    </div>
  </div>
</div>
