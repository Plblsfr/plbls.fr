<script lang="ts">
  import { Bouton, Segments } from '@plbls/ui-svelte'
  import type { Editeur } from './editeur.svelte'
  import { COURBE_DROITE, histogramme, interpoler, type Canal, type Point } from './modele'
  import { reduire } from './masques'

  let { ed }: { ed: Editeur } = $props()

  const CANAUX: { valeur: Canal; label: string }[] = [{ valeur: 'rgb', label: 'Tout' }, { valeur: 'r', label: 'Rouge' }, { valeur: 'g', label: 'Vert' }, { valeur: 'b', label: 'Bleu' }]
  const COULEURS: Record<Canal, string> = { rgb: '#f7f3ee', r: '#e8634a', g: '#5fb37a', b: '#5a8fd8' }
  let canal = $state<Canal>('rgb')
  let svg = $state<SVGSVGElement>()
  let pris = -1

  const points = $derived(ed.r.curves?.[canal] ?? COURBE_DROITE)
  const trace = $derived(Array.from(interpoler(points), (y, x) => `${x ? 'L' : 'M'}${x} ${255 - y}`).join(''))
  const fond = $derived.by(() => {
    const base = ed.pret && ed.atelier?.base
    if (!base) return ''
    const ctx = reduire(base, 200)
    const h = histogramme(ctx.getImageData(0, 0, ctx.canvas.width, ctx.canvas.height).data)
    const haut = Math.max(1, [...h].sort((a, b) => b - a)[4])
    return `M0 255${Array.from(h, (n, i) => `L${i} ${255 - Math.min(1, n / haut) * 200}`).join('')}L255 255Z`
  })
  const noir = $derived(Math.round(points[0][0] * 100))
  const blanc = $derived(Math.round(points[points.length - 1][0] * 100))

  const poser = (p: Point[]) => ed.regler({ curves: { ...ed.r.curves, [canal]: p } })
  const valider = () => ed.valider(canal === 'rgb' ? 'Courbes' : `Courbe ${CANAUX.find((c) => c.valeur === canal)!.label.toLowerCase()}`)
  const borne = (v: number, a: number, b: number) => Math.min(b, Math.max(a, v))

  function lieu(e: PointerEvent): Point {
    const b = svg!.getBoundingClientRect()
    return [borne((e.clientX - b.left) / b.width, 0, 1), borne(1 - (e.clientY - b.top) / b.height, 0, 1)]
  }
  function saisir(e: PointerEvent) {
    const [x, y] = lieu(e)
    svg!.setPointerCapture(e.pointerId)
    pris = points.findIndex((p) => Math.hypot(p[0] - x, p[1] - y) < 0.08)
    if (pris < 0 && points.length < 8 && x > points[0][0] && x < points[points.length - 1][0]) {
      const liste = [...points, [x, y] as Point].sort((a, b) => a[0] - b[0])
      pris = liste.findIndex((p) => p[0] === x)
      poser(liste)
    }
  }
  function placer(i: number, [x, y]: Point) {
    const liste = [...points]
    liste[i] = [borne(x, i ? liste[i - 1][0] + 0.02 : 0, i < liste.length - 1 ? liste[i + 1][0] - 0.02 : 1), borne(y, 0, 1)]
    poser(liste)
  }
  const bouger = (e: PointerEvent) => { if (pris >= 0) placer(pris, lieu(e)) }
  const lacher = () => { if (pris >= 0) valider(); pris = -1 }
  function retirer(i: number) {
    if (i <= 0 || i >= points.length - 1) return
    poser(points.filter((_, k) => k !== i))
    valider()
  }
  function touche(e: KeyboardEvent, i: number) {
    const d = { ArrowLeft: [-0.02, 0], ArrowRight: [0.02, 0], ArrowUp: [0, 0.02], ArrowDown: [0, -0.02] }[e.key]
    if (d) placer(i, [points[i][0] + d[0], points[i][1] + d[1]])
    else if (e.key === 'Delete' || e.key === 'Backspace') return retirer(i)
    else return
    e.preventDefault()
    valider()
  }
</script>

<div class="pel-courbes">
  <Segments label="Canal" options={CANAUX} bind:valeur={canal} />
  <svg bind:this={svg} viewBox="0 0 255 255" role="group" aria-label="Courbe de tons" onpointerdown={saisir} onpointermove={bouger} onpointerup={lacher} onpointercancel={lacher}>
    <path d={fond} fill="#3b3632" />
    <path d="M64 0V255M128 0V255M191 0V255M0 64H255M0 128H255M0 191H255" stroke="#ffffff1f" vector-effect="non-scaling-stroke" />
    <path d={trace} fill="none" stroke={COULEURS[canal]} stroke-width="2" vector-effect="non-scaling-stroke" />
    {#each points as p, i (i)}
      <circle cx={p[0] * 255} cy={255 - p[1] * 255} r="6" fill={COULEURS[canal]} role="slider" tabindex="0" aria-label="Point {i + 1}" aria-valuenow={Math.round(p[1] * 100)} aria-valuetext="entrée {Math.round(p[0] * 100)} %, sortie {Math.round(p[1] * 100)} %" onkeydown={(e) => touche(e, i)} ondblclick={() => retirer(i)} />
    {/each}
  </svg>
  <p class="pel-regle-aide">Appuie sur la courbe pour ajouter un point, double appui sur un point pour l’enlever</p>
  <label class="pel-curseur"><span>Point noir</span><input type="range" min="0" max="45" value={noir} oninput={(e) => placer(0, [Number(e.currentTarget.value) / 100, points[0][1]])} onchange={valider} /><span class="pel-curseur-valeur" aria-hidden="true">{noir}</span></label>
  <label class="pel-curseur"><span>Point blanc</span><input type="range" min="55" max="100" value={blanc} oninput={(e) => placer(points.length - 1, [Number(e.currentTarget.value) / 100, points[points.length - 1][1]])} onchange={valider} /><span class="pel-curseur-valeur" aria-hidden="true">{blanc}</span></label>
  <Bouton variante="discret" compact disabled={!ed.r.curves?.[canal]} onclick={() => { poser(COURBE_DROITE); valider() }}>Remettre la courbe droite</Bouton>
</div>
