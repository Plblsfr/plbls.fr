<script lang="ts">
  import { Icon, Modal, BoutonIcone, Bouton, ChampRecherche, Segments, surcoucheOuverte } from '@plbls/ui-svelte'
  import { onDestroy, tick, untrack } from 'svelte'
  import { completerEntete } from '../../../../web/estompe/src/lib/entete.svelte'
  import {
    actionClavier, ajouterTexte, axe, bloc, bornerCadre, bornerTexte, bornes, cadencesPossibles, cadreAu, CADRE_PLEIN, clipsDe, couper, deplacer, deplacerClip, duree, dureeFinale, formatDe, formaterTemps, gain, HABILLAGES,
    hauteursPossibles, imageDe, lieu, lireTemps, pas, pics, POLICES, position, RACCOURCIS, RAPPORTS, recadrer, regler, reglerSegment, reglerSortie, reglerTexte, retirerClip, retirerTexte, rogner, saccade, sourceDe, sourcesDe,
    suite, tempsImage, TEXTE_MAX, textesA, traceOnde, versAxe, versMontage, VITESSES, type Action, type Cadre, type ClipOuvert, type Cote, type Habillage, type Lieu, type Montage, type Rapport, type Texte,
  } from './montage'
  import { ajouterAuMontage, defaire, editeur, exporter, fermerEditeur, modifier, policePrete, refaire, tracerTexte } from './montage.svelte'
  import { detailsClip, dureeClip, sousTitreClip, titreNom, trierClips, trouverClips } from './replay'
  import { replay, urlFichier } from './replay.svelte'

  const POINTS = 600
  const parImage = 'requestVideoFrameCallback' in HTMLVideoElement.prototype
  const pourcent = (x: number) => `${x * 100}%`

  const m = $derived(editeur.historique!.present)
  const clips = $derived(editeur.clips)
  const sources = $derived(sourcesDe(clips))

  let racine = $state<HTMLElement>()
  let ecran = $state<HTMLElement>()
  let ligne = $state<HTMLElement>()
  let videos = $state<Record<string, HTMLVideoElement>>({})
  let ou = $state<Lieu>({ i: 0, t: untrack(() => m.segments[0].debut) })
  let lecture = $state(false)
  let illisibles = $state<Record<string, boolean>>({})
  let choisi = $state(-1)
  let glisse = $state<{ cote: Cote; t: number; i: number } | null>(null)
  let ecoute = $state<Record<number, number>>({})
  let son = $state<Record<string, 'chargement' | 'pret' | 'erreur'>>({})
  let ondes = $state<Record<string, string[]>>({})
  let recadrage = $state(false)
  let cadreGlisse = $state<Cadre | null>(null)
  let texteChoisi = $state(-1)
  let texteGlisse = $state<{ k: number; patch: Partial<Texte> } | null>(null)
  let boites = $state<Record<number, { x: number; y: number; l: number; h: number }>>({})
  let ajout = $state(false)
  let sortie = $state(false)
  let cherche = $state('')
  let heureFausse = $state('')
  let largeurFenetre = $state(0)
  let sansImage = $state<Record<string, boolean>>({})
  let champTexte = $state<HTMLTextAreaElement>()

  const i = $derived(Math.min(ou.i, m.segments.length - 1))
  const seg = $derived(m.segments[i])
  const t = $derived(Math.min(seg.fin, Math.max(seg.debut, ou.t)))
  const u = $derived(position(m, { i, t }))
  const cible = $derived(choisi >= 0 && choisi < m.segments.length ? choisi : i)
  const segCible = $derived(m.segments[cible])
  const srcCible = $derived(sources[segCible.source])
  const clipCible = $derived(clips.find((c) => c.source === segCible.source)!)
  const debutBloc = $derived(bloc(m, cible)[0])
  const vue = $derived(glisse ? rogner(m, sources[m.segments[glisse.i].source], glisse.cote, glisse.t, glisse.i) : m)
  const ligneTemps = $derived(axe(m))
  const { total } = $derived(ligneTemps)
  const b = $derived(bornes(vue, debutBloc))
  const avant = $derived(bornes(m, debutBloc))
  const bordA = $derived({ debut: ligneTemps.debuts[debutBloc] + b.debut - avant.debut, fin: ligneTemps.debuts[debutBloc] + b.fin - avant.debut })
  const retrait = $derived(!glisse ? null : glisse.cote === 'debut' ? { a: ligneTemps.debuts[debutBloc], l: b.debut - avant.debut } : { a: bordA.fin, l: avant.fin - b.fin })
  const finale = $derived(dureeFinale(vue))
  const format = $derived(formatDe(m, sources))
  const temps = $derived(versMontage(m, u))
  const ordre = $derived(clipsDe(m))
  const nombrePistes = $derived(Math.max(0, ...ordre.map((c) => sources[c].pistes)))
  const cadre = $derived(cadreGlisse ?? m.cadre)
  const textes = $derived(m.textes.map((x, k) => (texteGlisse?.k === k ? bornerTexte({ ...x, ...texteGlisse.patch }, dureeFinale(m)) : x)))
  const visibles = $derived(recadrage ? [] : textesA({ ...m, textes }, temps))
  const texte = $derived(textes[texteChoisi])
  const travail = $derived(replay.travaux.find((x) => x.source === editeur.id && x.pct !== undefined))
  const disponibles = $derived(replay.clips.filter((c) => !ordre.includes(c.chemin.split(/[\\/]/).pop()!)))
  const pc = (x: number) => pourcent(x / total)

  let ctx: AudioContext | null = null
  const tampons: Record<string, AudioBuffer[]> = {}
  const gains: Record<string, GainNode[]> = {}
  const lecteurs: Record<string, HTMLAudioElement[]> = {}
  let joues: (AudioBufferSourceNode | HTMLAudioElement)[] = []
  let depart = { horloge: 0, t: 0 }
  let detruit = false

  const actif = () => videos[seg.source]
  function arreterSon() {
    for (const s of joues) {
      if (s instanceof HTMLAudioElement) s.pause()
      else { s.onended = null; s.stop(); s.disconnect() }
    }
    joues = []
  }
  function lecteursDe(c: ClipOuvert, contexte: AudioContext) {
    return (lecteurs[c.source] ??= c.pistes.map((p, k) => {
      const a = new Audio()
      a.crossOrigin = 'anonymous'
      a.preservesPitch = true
      a.src = urlFichier(p.chemin)
      contexte.createMediaElementSource(a).connect(gains[c.source][k])
      return a
    }))
  }
  function demarrerSon(instant: number) {
    arreterSon()
    const [c, clip] = [ctx, clips.find((x) => x.source === seg.source)]
    if (!c || !clip || son[clip.source] !== 'pret' || !clip.pistes.length) return
    void c.resume()
    if (seg.vitesse === 1) {
      joues = tampons[clip.source].flatMap((tampon, k) => {
        if (instant >= tampon.duration) return []
        const s = c.createBufferSource()
        s.buffer = tampon
        s.connect(gains[clip.source][k])
        s.start(0, Math.max(0, instant))
        return [s]
      })
    } else {
      joues = lecteursDe(clip, c).map((a) => {
        a.playbackRate = seg.vitesse
        a.currentTime = Math.max(0, instant)
        a.play().catch(() => {})
        return a
      })
    }
    depart = { horloge: c.currentTime, t: instant }
  }
  function recalerSon(instant: number) {
    const premier = joues[0]
    if (!ctx || !premier) return
    const estime = premier instanceof HTMLAudioElement ? premier.currentTime : depart.t + ctx.currentTime - depart.horloge
    if (Math.abs(estime - instant) > (seg.vitesse === 1 ? 0.04 : 0.1)) demarrerSon(instant)
  }
  async function chargerSon(c: ClipOuvert) {
    son[c.source] = c.pistes.length ? 'chargement' : 'pret'
    if (!c.pistes.length) return
    try {
      const contexte = (ctx ??= new AudioContext())
      gains[c.source] = c.pistes.map(() => { const g = contexte.createGain(); g.connect(contexte.destination); return g })
      const lus = await Promise.all(c.pistes.map(async (p) => contexte.decodeAudioData(await (await fetch(urlFichier(p.chemin))).arrayBuffer())))
      if (detruit) return
      const entier = duree(sourceDe(c))
      tampons[c.source] = lus
      ondes[c.source] = lus.map((x) => traceOnde(pics(Array.from({ length: x.numberOfChannels }, (_, k) => x.getChannelData(k)), Math.max(1, Math.round((POINTS * Math.min(x.duration, entier)) / entier)))))
      son[c.source] = 'pret'
      const v = actif()
      if (v && !v.paused && seg.source === c.source) demarrerSon(v.currentTime)
    } catch {
      son[c.source] = 'erreur'
    }
  }
  $effect(() => {
    const nouveaux = clips.filter((c) => !(c.source in untrack(() => son)))
    untrack(() => { for (const c of nouveaux) void chargerSon(c) })
  })
  $effect(() => {
    for (const c of clips) {
      if (son[c.source] !== 'pret') continue
      gains[c.source]?.forEach((g, k) => { g.gain.value = c.source === seg.source && seg.muet ? 0 : c.source === segCible.source && ecoute[k] !== undefined ? ecoute[k] : gain(m, sources[c.source], k) })
    }
  })
  onDestroy(() => {
    detruit = true
    arreterSon()
    void ctx?.close()
  })

  function placer(l: Lieu, jouer = false, avant = actif()) {
    const s = m.segments[l.i]
    const ips = sources[s.source].ips
    const image = Math.min(Math.round(s.fin * ips) - 1, Math.max(Math.round(s.debut * ips), imageDe(l.t, ips)))
    ou = { i: l.i, t: image / ips }
    const v = videos[s.source]
    if (avant && avant !== v) avant.pause()
    if (!v) return
    v.playbackRate = s.vitesse
    v.currentTime = tempsImage(image, ips)
    if (jouer && v.paused) v.play().catch(() => (lecture = false))
  }
  function aller(vers: number) {
    actif()?.pause()
    placer(lieu(m, Math.min(Math.max(0, vers), axe(m).total - 1e-6)))
  }
  function suivre(instant: number) {
    const ips = sources[seg.source].ips
    ou = { i, t: Math.min(Math.round(seg.fin * ips) - 1, Math.max(Math.round(seg.debut * ips), imageDe(instant, ips))) / ips }
    const s = suite(m, { i, t: instant + 1 / ips }, sources)
    if (!s) return recalerSon(instant)
    if ('fin' in s) actif()?.pause()
    else placer(s.aller, true)
  }
  function image(v: HTMLVideoElement, instant: number) {
    if (v.paused || v !== actif()) return
    if (!v.seeking) suivre(instant)
    if (!v.paused && v === actif()) v.requestVideoFrameCallback((_, meta) => image(v, meta.mediaTime))
  }
  const evenement = (e: Event, faire: (v: HTMLVideoElement) => void) => { if (e.currentTarget === actif()) faire(e.currentTarget as HTMLVideoElement) }
  function demarre(v: HTMLVideoElement) {
    lecture = true
    if (parImage) v.requestVideoFrameCallback((_, meta) => image(v, meta.mediaTime))
  }
  function basculerLecture() {
    const v = actif()
    if (!v || illisibles[seg.source]) return
    if (!v.paused) return v.pause()
    const premier = m.segments.findIndex((s) => s.garde)
    if (premier < 0) return
    const s = suite(m, { i, t: t + 1 / sources[seg.source].ips }, sources)
    if (s) placer('fin' in s ? { i: premier, t: m.segments[premier].debut } : s.aller, true)
    else v.play().catch(() => (lecture = false))
  }
  function image1(n: number) {
    actif()?.pause()
    placer(pas(m, { i, t }, n, sources))
  }
  function changer(apres: Montage, selection = -1) {
    const [ici, v] = [u, actif()]
    if (!modifier(apres)) return
    choisi = selection
    v?.pause()
    placer(lieu(m, Math.min(ici, axe(m).total - 1e-6)), false, v)
  }
  function versBord(cote: Cote) {
    const [a, z] = bloc(m, cible)
    const v = actif()
    v?.pause()
    placer(cote === 'debut' ? { i: a, t: m.segments[a].debut } : { i: z - 1, t: m.segments[z - 1].fin }, false, v)
  }
  function rognerBord(cote: Cote, vers: number, j = cible) {
    const [a] = bloc(m, j)
    modifier(rogner(m, sources[m.segments[j].source], cote, vers, j))
    choisi = a
    versBord(cote)
    choisi = -1
  }
  function historique(faire: () => void) {
    const [ici, v] = [u, actif()]
    validerTexte()
    faire()
    choisi = -1
    texteChoisi = -1
    v?.pause()
    placer(lieu(m, Math.min(ici, axe(m).total - 1e-6)), false, v)
  }
  const basculerSegment = () => modifier(reglerSegment(m, cible, { garde: !segCible.garde }))
  const couperIci = () => changer(couper(m, sources[seg.source], t, i))
  const ACTIONS: Record<Action, () => void> = {
    lecture: basculerLecture, precedente: () => image1(-1), suivante: () => image1(1), couper: couperIci,
    annuler: () => historique(defaire), retablir: () => historique(refaire), basculer: () => (texte ? supprimerTexte() : basculerSegment()),
  }
  function renoncer(champ: HTMLElement | null) {
    if (champ) champ.blur()
    else if (recadrage) recadrage = false
    else if (choisi >= 0 || texteChoisi >= 0) choisi = texteChoisi = -1
    else fermerEditeur()
  }
  function clavier(e: KeyboardEvent) {
    const cibleClavier = e.target as HTMLElement
    if (!racine || !(racine.contains(cibleClavier) || cibleClavier === document.body) || e.defaultPrevented || surcoucheOuverte()) return
    const champ = cibleClavier.matches('input:not([type="range"]), textarea, select, [contenteditable="true"]')
    if (e.key === 'Escape') { e.preventDefault(); renoncer(champ ? cibleClavier : null); return }
    const action = actionClavier(e, champ)
    if (!action || (action === 'lecture' && cibleClavier.matches('button, a')) || (['lecture', 'precedente', 'suivante'].includes(action) && cibleClavier.matches('input[type="range"]'))) return
    e.preventDefault()
    ACTIONS[action]()
  }

  const axeA = (e: PointerEvent) => {
    const r = ligne!.getBoundingClientRect()
    return Math.min(total, Math.max(0, ((e.clientX - r.left) / Math.max(1, r.width)) * total))
  }
  const capture = (e: PointerEvent) => {
    const el = e.currentTarget as HTMLElement
    if (e.type === 'pointerdown') el.setPointerCapture(e.pointerId)
    return el.hasPointerCapture(e.pointerId)
  }
  function tete(e: PointerEvent) {
    if (capture(e) && ligne) aller(axeA(e))
  }
  let prise = { x: 0, y: 0, borne: 0, debut: 0, fin: 0, cadre: CADRE_PLEIN as Cadre }
  function montrerBord(cote: Cote) {
    const { ips } = srcCible
    const v = actif()
    if (v) v.currentTime = tempsImage(cote === 'debut' ? Math.round(b.debut * ips) : Math.round(b.fin * ips) - 1, ips)
  }
  function poignee(e: PointerEvent, cote: Cote) {
    if (e.type === 'pointerdown') {
      validerTexte()
      texteChoisi = -1
      prise = { ...prise, x: e.clientX, borne: bornes(m, cible)[cote] }
      versBord(cote)
    }
    if (!capture(e) || !ligne) return
    const instant = prise.borne + ((e.clientX - prise.x) / Math.max(1, ligne.getBoundingClientRect().width)) * total
    if (e.type === 'pointermove') {
      glisse = { cote, t: instant, i: glisse?.i ?? cible }
      montrerBord(cote)
    } else if (e.type !== 'pointerdown') {
      const fin = glisse
      glisse = null
      if (fin) rognerBord(fin.cote, fin.t, fin.i)
    }
  }
  function poigneeClavier(e: KeyboardEvent, cote: Cote) {
    const actuel = bornes(m, cible)[cote]
    const saut = e.shiftKey ? 1 : 1 / srcCible.ips
    const vers = e.key === 'ArrowLeft' ? actuel - saut : e.key === 'ArrowRight' ? actuel + saut : e.key === 'Home' ? 0 : e.key === 'End' ? srcCible.dureeS : null
    if (vers === null) return
    e.preventDefault()
    e.stopPropagation()
    rognerBord(cote, vers)
  }
  function teteClavier(e: KeyboardEvent) {
    const saut = e.shiftKey ? sources[seg.source].ips : 1
    const vers = e.key === 'ArrowLeft' ? pas(m, { i, t }, -saut, sources) : e.key === 'ArrowRight' ? pas(m, { i, t }, saut, sources) : e.key === 'Home' ? lieu(m, 0) : e.key === 'End' ? lieu(m, axe(m).total) : null
    if (vers === null) return
    e.preventDefault()
    e.stopPropagation()
    actif()?.pause()
    placer(vers)
  }
  function saisie(champ: HTMLInputElement, nom: string, appliquerTemps: (instant: number) => void, actuel: () => number) {
    const lu = lireTemps(champ.value)
    heureFausse = lu === null ? nom : ''
    if (lu === null) return
    appliquerTemps(lu)
    champ.value = formaterTemps(actuel())
  }
  const volume = (k: number) => m.volumes[segCible.source]?.[k] ?? { volume: 1, muet: false }
  function reglerVolume(k: number, valeur: number) {
    delete ecoute[k]
    modifier(regler(m, srcCible, k, { volume: valeur / 100 }))
  }
  function choisir(j: number) {
    validerTexte()
    choisi = j
    texteChoisi = -1
    ecoute = {}
  }

  let porte = { genre: '', de: -1 }
  const saisir = (e: DragEvent, genre: string, de: number) => { porte = { genre, de }; e.dataTransfer?.setData('text/plain', String(de)) }
  const survoler = (e: DragEvent, genre: string) => { if (porte.genre === genre) e.preventDefault() }
  function deposer(e: DragEvent, genre: string, vers: number) {
    if (porte.genre !== genre) return
    e.preventDefault()
    changer(genre === 'segment' ? deplacer(m, porte.de, vers) : deplacerClip(m, ordre[porte.de], vers), genre === 'segment' ? vers : -1)
    porte = { genre: '', de: -1 }
  }

  function tirerCadre(e: PointerEvent, taille: boolean) {
    e.stopPropagation()
    if (e.type === 'pointerdown') prise = { ...prise, x: e.clientX, y: e.clientY, cadre: m.cadre }
    if (!capture(e) || !ecran) return
    const r = ecran.getBoundingClientRect()
    const [dx, dy, c] = [(e.clientX - prise.x) / Math.max(1, r.width), (e.clientY - prise.y) / Math.max(1, r.height), prise.cadre]
    const apres = bornerCadre(taille ? { ...c, l: Math.min(1 - c.x, c.l + dx), h: Math.min(1 - c.y, c.h + dy) } : { ...c, x: c.x + dx, y: c.y + dy }, format.toile)
    if (e.type === 'pointerup') { cadreGlisse = null; modifier(recadrer(m, apres, format.toile)) } else cadreGlisse = apres
  }
  function cadreClavier(e: KeyboardEvent) {
    const d = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key]
    if (!d) return
    e.preventDefault()
    e.stopPropagation()
    const [dx, dy, c] = [d[0] / 100, d[1] / 100, m.cadre]
    modifier(recadrer(m, e.shiftKey ? { ...c, l: Math.min(1 - c.x, c.l + dx), h: Math.min(1 - c.y, c.h + dy) } : { ...c, x: c.x + dx, y: c.y + dy }, format.toile))
  }

  function peindre(toile: HTMLCanvasElement, p: { t: Texte; k: number; l: number; h: number }) {
    let tour = 0
    const dessiner = (q: typeof p) => {
      const mien = ++tour
      void policePrete(q.t, q.l, q.h).then(() => { if (mien === tour) boites[q.k] = tracerTexte(toile, q.t, q.l, q.h) })
    }
    dessiner(p)
    return { update: dessiner, destroy: () => { tour = -1 } }
  }
  function validerTexte() {
    const g = texteGlisse
    if (!g || !('contenu' in g.patch || 'couleur' in g.patch)) return
    texteGlisse = null
    if (g.patch.contenu !== undefined && !g.patch.contenu.trim()) enleverTexte(g.k)
    else modifier(reglerTexte(m, g.k, g.patch))
  }
  function enleverTexte(k: number) {
    modifier(retirerTexte(m, k))
    if (texteChoisi === k) texteChoisi = -1
    else if (texteChoisi > k) texteChoisi--
  }
  function prendreTexte(k: number) {
    validerTexte()
    choisi = -1
    texteChoisi = Math.min(k, m.textes.length - 1)
  }
  const ecrireTexte = (patch: Partial<Texte>) => (texteGlisse = { k: texteChoisi, patch })
  function choisirTexte(k: number) {
    prendreTexte(k)
    const x = m.textes[k]
    if (x && (temps < x.debut || temps >= x.fin)) aller(versAxe(m, x.debut))
  }
  function tirerTexte(e: PointerEvent, k: number) {
    if (e.type === 'pointerdown') { prise = { ...prise, x: e.clientX, y: e.clientY, debut: m.textes[k].x, fin: m.textes[k].y }; prendreTexte(k) }
    if (!capture(e) || !ecran) return
    const r = ecran.getBoundingClientRect()
    const patch = { x: prise.debut + (e.clientX - prise.x) / Math.max(1, r.width), y: prise.fin + (e.clientY - prise.y) / Math.max(1, r.height) }
    if (e.type === 'pointerup') { texteGlisse = null; modifier(reglerTexte(m, k, patch)) } else texteGlisse = { k, patch }
  }
  function texteClavier(e: KeyboardEvent, k: number) {
    const d = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key]
    if (!d) return
    e.preventDefault()
    e.stopPropagation()
    const pasTexte = e.shiftKey ? 0.05 : 0.01
    modifier(reglerTexte(m, k, { x: m.textes[k].x + d[0] * pasTexte, y: m.textes[k].y + d[1] * pasTexte }))
  }
  function tirerIntervalle(e: PointerEvent, k: number, bord: Cote | null) {
    e.stopPropagation()
    if (e.type === 'pointerdown') { prise = { ...prise, borne: versMontage(m, axeA(e)), debut: m.textes[k].debut, fin: m.textes[k].fin }; prendreTexte(k) }
    if (!capture(e) || !ligne) return
    const instant = versMontage(m, axeA(e))
    const ecart = Math.min(dureeFinale(m) - prise.fin, Math.max(-prise.debut, instant - prise.borne))
    const patch = bord === 'debut' ? { debut: Math.min(instant, prise.fin - 0.1) } : bord === 'fin' ? { fin: Math.max(instant, prise.debut + 0.1) } : { debut: prise.debut + ecart, fin: prise.fin + ecart }
    if (e.type === 'pointerup') { texteGlisse = null; modifier(reglerTexte(m, k, patch)) } else texteGlisse = { k, patch }
  }
  async function nouveauTexte() {
    validerTexte()
    const n = m.textes.length
    if (!modifier(ajouterTexte(m, temps)) || m.textes.length === n) return
    recadrage = false
    prendreTexte(n)
    await tick()
    champTexte?.focus()
    champTexte?.select()
  }
  const supprimerTexte = () => { texteGlisse = null; enleverTexte(texteChoisi) }
  const reglerLeTexte = (patch: Partial<Texte>) => modifier(reglerTexte(m, texteChoisi, patch))
  async function ajouter(c: (typeof disponibles)[number]) {
    ajout = false
    await ajouterAuMontage(c)
  }
  function lancer(envoyer: boolean) {
    sortie = false
    void exporter(envoyer)
  }

  completerEntete(() => ({ titre: titreNom(m.nom), detail: largeurFenetre >= 1100 ? 'Montage' : undefined, retour: { label: 'Retour aux clips', onclick: fermerEditeur }, outils, action }))
</script>

{#snippet outils()}
  <BoutonIcone icone="annule" label="Annuler" raccourci="Ctrl + Z" onclick={ACTIONS.annuler} disabled={!editeur.historique?.passe.length} />
  <BoutonIcone icone="retablis" label="Rétablir" raccourci="Ctrl + Y" onclick={ACTIONS.retablir} disabled={!editeur.historique?.futur.length} />
{/snippet}
{#snippet heure(nom: string, valeur: number, appliquerTemps: (instant: number) => void, actuel: () => number)}
  <div class="ed-heure">
    <label>{nom}<input class="plbls-input v-mono" class:plbls-input--error={heureFausse === nom} inputmode="decimal" value={formaterTemps(valeur)} aria-invalid={heureFausse === nom} aria-describedby={heureFausse === nom ? 'ed-heure-fausse' : undefined} onchange={(e) => saisie(e.currentTarget, nom, appliquerTemps, actuel)} /></label>
    {#if heureFausse === nom}<span class="ed-fausse" id="ed-heure-fausse" role="alert">Écris une heure comme 0:12,50.</span>{/if}
  </div>
{/snippet}
{#snippet action()}<Bouton onclick={() => (sortie = true)} disabled={!!travail || finale <= 0} title={finale <= 0 ? 'Garde au moins un passage' : travail ? 'Un export est déjà en cours' : undefined}><Icon name="telecharge" size={16} />Exporter</Bouton>{/snippet}

<svelte:window onkeydown={clavier} bind:innerWidth={largeurFenetre} />

<div class="ed-page" bind:this={racine}>
  {#if editeur.message}
    <div class="v-alert {editeur.message.genre}" role={editeur.message.genre === 'dgr' ? 'alert' : 'status'}>
      <Icon name={editeur.message.genre === 'ok' ? 'ok' : 'alerte'} size={18} /><span class="grow">{editeur.message.texte}</span>
      {#if editeur.message.action}{@const { label, run } = editeur.message.action}<Bouton compact icone="envoi" onclick={() => void run()}>{label}</Bouton>{/if}
      <BoutonIcone icone="x" label="Fermer le message" taille="sm" tailleIcone={16} onclick={() => (editeur.message = null)} />
    </div>
  {/if}
  <div class="ed-clips" role="list" aria-label="Clips du montage">
    {#each ordre as nom, k (nom)}
      <div class="ed-clip" class:actif={nom === segCible.source} role="listitem" draggable="true" ondragstart={(e) => saisir(e, 'clip', k)} ondragover={(e) => survoler(e, 'clip')} ondrop={(e) => deposer(e, 'clip', k)}>
        <Icon name="film" size={16} /><span class="v-ell" title={titreNom(nom)}>{titreNom(nom)}</span><span class="v-mono v-mute">{dureeClip(sources[nom].dureeS)}</span>
        <BoutonIcone icone="gauche" label="Déplacer {titreNom(nom)} vers le début" titre="Déplacer vers le début" taille="sm" tailleIcone={14} disabled={k === 0} onclick={() => changer(deplacerClip(m, nom, k - 1))} />
        <BoutonIcone icone="droite" label="Déplacer {titreNom(nom)} vers la fin" titre="Déplacer vers la fin" taille="sm" tailleIcone={14} disabled={k === ordre.length - 1} onclick={() => changer(deplacerClip(m, nom, k + 1))} />
        <BoutonIcone icone="x" label="Retirer {titreNom(nom)} du montage" titre="Retirer du montage (le fichier reste dans la galerie)" taille="sm" tailleIcone={14} disabled={ordre.length === 1} onclick={() => changer(retirerClip(m, nom))} />
      </div>
    {/each}
    <Bouton variante="contour" compact onclick={() => { cherche = ''; ajout = true }} disabled={!!editeur.preparation}><Icon name="plus" size={16} />Ajouter un clip</Bouton>
  </div>
  <div class="ed-ecran">
    <div class="ed-cadre" bind:this={ecran} style:width="min(100%, calc(var(--haut) * {recadrage ? format.toile[0] / format.toile[1] : format.largeur / format.hauteur}))" style:aspect-ratio="{recadrage ? format.toile[0] : format.largeur} / {recadrage ? format.toile[1] : format.hauteur}">
      <div class="ed-toile" style:left={recadrage ? '0' : pourcent(-format.cadre[2] / format.cadre[0])} style:top={recadrage ? '0' : pourcent(-format.cadre[3] / format.cadre[1])}
        style:width={recadrage ? '100%' : pourcent(format.toile[0] / format.cadre[0])} style:height={recadrage ? '100%' : pourcent(format.toile[1] / format.cadre[1])}>
        {#each clips as c (c.source)}
          <!-- svelte-ignore a11y_media_has_caption -->
          <video bind:this={videos[c.source]} class:ed-video={c.source === seg.source} hidden={c.source !== seg.source || illisibles[c.source]} muted playsinline preload="auto" src={urlFichier(c.apercu)}
            onerror={() => (illisibles[c.source] = true)} onloadedmetadata={(e) => evenement(e, () => placer({ i, t }))} onclick={basculerLecture}
            onplay={(e) => evenement(e, demarre)} onpause={(e) => evenement(e, () => { lecture = false; arreterSon() })} onplaying={(e) => evenement(e, (v) => demarrerSon(v.currentTime))}
            onwaiting={(e) => evenement(e, arreterSon)} onseeking={(e) => evenement(e, arreterSon)} onratechange={(e) => evenement(e, (v) => !v.paused && !v.seeking && demarrerSon(v.currentTime))}
            onseeked={(e) => evenement(e, (v) => !v.paused && demarrerSon(v.currentTime))} ontimeupdate={(e) => evenement(e, (v) => !v.paused && !v.seeking && !parImage && suivre(v.currentTime))}></video>
        {/each}
        {#if illisibles[seg.source]}<p class="ed-illisible" role="alert">Le lecteur intégré ne sait pas lire l’aperçu de ce clip. Le montage et l’export restent possibles, sans image.</p>{/if}
      </div>
      {#each visibles as k (k)}
        <canvas class="ed-texte" use:peindre={{ t: textes[k], k, l: format.largeur, h: format.hauteur }}></canvas>
        {#if boites[k]}
          <div class="ed-prise" class:choisie={texteChoisi === k} role="slider" tabindex="0" aria-label="Position du texte « {textes[k].contenu} »" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(textes[k].x * 100)}
            aria-valuetext="{Math.round(textes[k].x * 100)} % depuis la gauche, {Math.round(textes[k].y * 100)} % depuis le haut" style:left={pourcent(boites[k].x)} style:top={pourcent(boites[k].y)} style:width={pourcent(boites[k].l)} style:height={pourcent(boites[k].h)}
            onpointerdown={(e) => tirerTexte(e, k)} onpointermove={(e) => tirerTexte(e, k)} onpointerup={(e) => tirerTexte(e, k)} onkeydown={(e) => texteClavier(e, k)}></div>
        {/if}
      {/each}
      {#if recadrage}
        <div class="ed-rogne" role="slider" tabindex="0" aria-label="Cadre de sortie" aria-valuemin="5" aria-valuemax="100" aria-valuenow={Math.round(cadre.l * 100)}
          aria-valuetext="{Math.round(cadre.l * 100)} % de la largeur, {Math.round(cadre.h * 100)} % de la hauteur, à {Math.round(cadre.x * 100)} % de la gauche et {Math.round(cadre.y * 100)} % du haut"
          style:left={pourcent(cadre.x)} style:top={pourcent(cadre.y)} style:width={pourcent(cadre.l)} style:height={pourcent(cadre.h)}
          onpointerdown={(e) => tirerCadre(e, false)} onpointermove={(e) => tirerCadre(e, false)} onpointerup={(e) => tirerCadre(e, false)} onkeydown={cadreClavier}>
          <span class="ed-coin" role="presentation" onpointerdown={(e) => tirerCadre(e, true)} onpointermove={(e) => tirerCadre(e, true)} onpointerup={(e) => tirerCadre(e, true)}></span>
        </div>
      {/if}
    </div>
  </div>
  <div class="ed-table">
    <div class="ed-noms">
      <div class="ed-nom ed-h-regle v-note">Montage : {formaterTemps(temps)} / {formaterTemps(finale)}</div>
      <div class="ed-nom ed-h-piste"><Icon name="film" size={16} /><span class="grow v-ell">Vidéo</span></div>
      {#each { length: nombrePistes } as _, k (k)}
        {@const p = clipCible.pistes[k]}
        {@const v = volume(k)}
        {@const niveau = Math.round((ecoute[k] ?? v.volume) * 100)}
        <div class="ed-nom ed-h-piste">
          {#if p}
            <button class="v-ib sm" aria-pressed={v.muet} aria-label="Couper le son : {p.nom}" title={v.muet ? 'Remettre le son' : 'Couper le son'} onclick={() => modifier(regler(m, srcCible, k, { muet: !v.muet }))}><Icon name={v.muet ? 'volcoupe' : 'vol'} size={16} /></button>
            <span class="ed-piste v-ell" title="{p.nom} de {titreNom(segCible.source)}">{p.nom}</span>
            <input type="range" min="0" max="200" step="5" value={niveau} disabled={v.muet} aria-label="Volume : {p.nom}" aria-valuetext="{niveau} %"
              oninput={(e) => (ecoute[k] = Number(e.currentTarget.value) / 100)} onchange={(e) => reglerVolume(k, Number(e.currentTarget.value))} />
            <span class="ed-pct v-mono">{v.muet ? 'muet' : `${niveau} %`}</span>
          {:else}
            <Icon name="volcoupe" size={16} /><span class="v-note v-ell">Pas de {k === 1 ? 'micro' : 'son'} dans ce clip</span>
          {/if}
        </div>
      {/each}
      {#each textes as x, k (k)}
        <div class="ed-nom ed-h-texte">
          <button class="ed-nom-texte v-ell" aria-pressed={texteChoisi === k} title={x.contenu} onclick={() => choisirTexte(k)}><Icon name="crayon" size={14} /><span class="v-ell">{x.contenu}</span></button>
        </div>
      {/each}
    </div>
    <div class="ed-ligne" bind:this={ligne}>
      <div class="ed-regle ed-h-regle" role="slider" tabindex="0" aria-label="Position dans le montage" aria-valuemin="0" aria-valuemax={finale} aria-valuenow={temps} aria-valuetext={formaterTemps(temps)}
        onpointerdown={tete} onpointermove={tete} onkeydown={teteClavier}>
        <span class="v-mono">0:00</span><span class="v-mono">{formaterTemps(finale)}</span>
      </div>
      <div class="ed-segments ed-h-piste">
        {#each m.segments as s, j (j)}
          <button class="ed-segment" class:retire={!s.garde} class:raccord={j > 0 && m.segments[j - 1].source !== s.source} aria-pressed={!texte && cible === j} style:left={pc(ligneTemps.debuts[j])} style:width={pc(s.fin - s.debut)}
            draggable="true" ondragstart={(e) => saisir(e, 'segment', j)} ondragover={(e) => survoler(e, 'segment')} ondrop={(e) => deposer(e, 'segment', j)} onclick={() => choisir(j)}
            aria-label="Passage {j + 1}, {titreNom(s.source)}, de {formaterTemps(s.debut)} à {formaterTemps(s.fin)}, {s.garde ? 'gardé' : 'retiré'}{s.vitesse === 1 ? '' : `, vitesse ${String(s.vitesse).replace('.', ',')}×`}{s.muet ? ', son coupé' : ''}"
            title="{titreNom(s.source)} : {formaterTemps(s.debut)} – {formaterTemps(s.fin)}{s.garde ? '' : ' (retiré)'}">{#if s.vitesse !== 1}<span class="v-mono">{String(s.vitesse).replace('.', ',')}×</span>{/if}{#if s.muet}<Icon name="volcoupe" size={12} />{/if}</button>
        {/each}
        {#each ['debut', 'fin'] as const as cote (cote)}
          <div class="ed-poignee {cote}" role="slider" tabindex="0" aria-label={cote === 'debut' ? 'Début gardé' : 'Fin gardée'} aria-valuemin="0" aria-valuemax={srcCible.dureeS} aria-valuenow={b[cote]} aria-valuetext={formaterTemps(b[cote])}
            style:left="clamp(-10px, {pc(bordA[cote])}, calc(100% + 10px))" onpointerdown={(e) => poignee(e, cote)} onpointermove={(e) => poignee(e, cote)} onpointerup={(e) => poignee(e, cote)} onpointercancel={(e) => poignee(e, cote)} onkeydown={(e) => poigneeClavier(e, cote)}></div>
        {/each}
      </div>
      {#each { length: nombrePistes } as _, k (k)}
        <div class="ed-onde ed-h-piste" role="presentation" onpointerdown={tete} onpointermove={tete}>
          {#each m.segments as s, j (j)}
            {@const entier = duree(sources[s.source])}
            {#if ondes[s.source]?.[k]}
              <svg class:muette={m.volumes[s.source]?.[k]?.muet || s.muet} viewBox="{(s.debut / entier) * POINTS} 0 {((s.fin - s.debut) / entier) * POINTS} 100" preserveAspectRatio="none" aria-hidden="true" style:left={pc(ligneTemps.debuts[j])} style:width={pc(s.fin - s.debut)}><path d={ondes[s.source][k]} /></svg>
            {:else if sources[s.source].pistes > k && son[s.source] !== 'pret'}
              <span class="v-note v-ell" style:left={pc(ligneTemps.debuts[j])} style:width={pc(s.fin - s.debut)}>{son[s.source] === 'erreur' ? 'Son illisible : aperçu muet, l’export garde le son.' : 'Préparation du son…'}</span>
            {/if}
          {/each}
        </div>
      {/each}
      {#each textes as x, k (k)}
        {@const gauche = versAxe(m, x.debut)}
        <div class="ed-h-texte ed-intervalles">
          <div class="ed-intervalle" class:choisi={texteChoisi === k} role="slider" tabindex="0" aria-label="Intervalle du texte « {x.contenu} »" aria-valuemin="0" aria-valuemax={finale} aria-valuenow={x.debut} aria-valuetext="de {formaterTemps(x.debut)} à {formaterTemps(x.fin)}"
            style:left={pc(gauche)} style:width={pc(Math.max(0, versAxe(m, Math.min(x.fin, finale)) - gauche))} onpointerdown={(e) => tirerIntervalle(e, k, null)} onpointermove={(e) => tirerIntervalle(e, k, null)} onpointerup={(e) => tirerIntervalle(e, k, null)}
            onkeydown={(e) => { const d = e.key === 'ArrowLeft' ? -1 : e.key === 'ArrowRight' ? 1 : 0; if (!d) return; e.preventDefault(); e.stopPropagation(); const ecart = Math.min(finale - x.fin, Math.max(-x.debut, d * (e.shiftKey ? 1 : 0.1))); texteChoisi = k; modifier(reglerTexte(m, k, { debut: x.debut + ecart, fin: x.fin + ecart })) }}>
            {#each ['debut', 'fin'] as const as bord (bord)}<span class="ed-bord {bord}" role="presentation" onpointerdown={(e) => tirerIntervalle(e, k, bord)} onpointermove={(e) => tirerIntervalle(e, k, bord)} onpointerup={(e) => tirerIntervalle(e, k, bord)}></span>{/each}
          </div>
        </div>
      {/each}
      {#each m.segments as s, j (j)}{#if !s.garde}<div class="ed-hors" style:left={pc(ligneTemps.debuts[j])} style:width={pc(s.fin - s.debut)} style:height="calc(var(--piste) * {nombrePistes})"></div>{/if}{/each}
      {#if retrait && retrait.l > 0}<div class="ed-retrait" style:left={pc(retrait.a)} style:width={pc(retrait.l)} style:height="calc(var(--piste) * {nombrePistes + 1})"></div>{/if}
      <div class="ed-tete" style:left="clamp(-10px, {pc(glisse ? bordA[glisse.cote] : u)}, calc(100% + 10px))"></div>
    </div>
  </div>
  <div class="ed-barre">
    <div class="ed-groupe">
      <BoutonIcone icone="precedent" label="Image précédente" raccourci="←" onclick={ACTIONS.precedente} />
      <button class="v-ib lg" onclick={basculerLecture} disabled={illisibles[seg.source] || finale <= 0} aria-label={lecture ? 'Pause' : 'Lecture'} title="{lecture ? 'Pause' : 'Lecture'} (Espace)"><Icon name={lecture ? 'pause' : 'lecture'} size={20} /></button>
      <BoutonIcone icone="suivant" label="Image suivante" raccourci="→" onclick={ACTIONS.suivante} />
      <span class="ed-temps v-mono" aria-live="off"><b>{formaterTemps(versMontage(m, u))}</b> / <span title="Durée finale après montage">{formaterTemps(finale)}</span></span>
    </div>
    <div class="ed-groupe">
      <Bouton variante="contour" compact onclick={couperIci} disabled={couper(m, sources[seg.source], t, i) === m} title="Poser un point de coupe (C)"><Icon name="ciseaux" size={16} />Couper ici</Bouton>
      <Bouton variante="contour" compact aria-pressed={recadrage} onclick={() => { recadrage = !recadrage; cadreGlisse = null }}><Icon name="recadre" size={16} />{recadrage ? 'Terminer le recadrage' : 'Recadrer'}</Bouton>
      <Bouton variante="contour" compact onclick={nouveauTexte}><Icon name="plus" size={16} />Ajouter un texte</Bouton>
    </div>
    <div class="ed-groupe ed-saisies">
      {@render heure('Position', temps, (x) => aller(versAxe(m, x)), () => temps)}
      {@render heure('Début', b.debut, (x) => rognerBord('debut', x), () => bornes(m, cible).debut)}
      {@render heure('Fin', b.fin, (x) => rognerBord('fin', x), () => bornes(m, cible).fin)}
    </div>
  </div>
  {#if recadrage}
    <div class="ed-panneau" role="group" aria-label="Recadrage">
      <label>Format
        <select class="plbls-select" value={m.cadre.rapport} onchange={(e) => modifier(recadrer(m, cadreAu(e.currentTarget.value as Rapport, m.cadre, format.toile), format.toile))}>
          {#each RAPPORTS as r (r)}<option value={r}>{r === 'libre' ? 'Libre' : r}</option>{/each}
        </select>
      </label>
      <Bouton variante="contour" compact onclick={() => modifier(recadrer(m, CADRE_PLEIN, format.toile))}>Image entière</Bouton>
      <span class="v-note">Sortie : {format.largeur} × {format.hauteur}. Le cadre vaut pour tout le montage ; glisse-le, tire son coin, ou règle-le aux flèches (Maj pour la taille).</span>
    </div>
  {:else if texte}
    <div class="ed-panneau" role="group" aria-label="Bloc de texte">
      <label class="ed-large">Texte<textarea class="plbls-textarea" rows="2" maxlength={TEXTE_MAX} bind:this={champTexte} value={texte.contenu} oninput={(e) => ecrireTexte({ contenu: e.currentTarget.value })} onchange={validerTexte}></textarea></label>
      <label>Police
        <select class="plbls-select" value={texte.police} onchange={(e) => reglerLeTexte({ police: e.currentTarget.value })}>{#each POLICES as p (p)}<option value={p}>{p}</option>{/each}</select>
      </label>
      <label>Taille<input type="range" min="2" max="40" step="1" value={Math.round(texte.taille * 100)} aria-valuetext="{Math.round(texte.taille * 100)} % du petit côté de l’image" oninput={(e) => (texteGlisse = { k: texteChoisi, patch: { taille: Number(e.currentTarget.value) / 100 } })}
        onchange={(e) => { texteGlisse = null; reglerLeTexte({ taille: Number(e.currentTarget.value) / 100 }) }} /></label>
      <label>Couleur<input type="color" value={texte.couleur} oninput={(e) => ecrireTexte({ couleur: e.currentTarget.value })} onchange={validerTexte} /></label>
      <label>Lisibilité
        <select class="plbls-select" value={texte.habillage} onchange={(e) => reglerLeTexte({ habillage: e.currentTarget.value as Habillage })}>{#each HABILLAGES as [id, nom] (id)}<option value={id}>{nom}</option>{/each}</select>
      </label>
      {@render heure('Apparaît à', texte.debut, (x) => reglerLeTexte({ debut: Math.min(x, texte.fin - 0.1) }), () => m.textes[texteChoisi]?.debut ?? 0)}
      {@render heure('Disparaît à', texte.fin, (x) => reglerLeTexte({ fin: x }), () => m.textes[texteChoisi]?.fin ?? 0)}
      <Bouton variante="contour" compact onclick={supprimerTexte}><Icon name="corbeille" size={16} />Supprimer le texte</Bouton>
      <span class="v-note">Glisse le texte dans l’aperçu pour le placer. Accents et émojis sont exportés tels qu’affichés ici.</span>
    </div>
  {:else}
    <div class="ed-panneau" role="group" aria-label="Passage choisi">
      <span class="ed-quoi v-ell" title={titreNom(segCible.source)}>Passage {cible + 1} · {titreNom(segCible.source)}</span>
      <label>Vitesse
        <select class="plbls-select" value={segCible.vitesse} onchange={(e) => changer(reglerSegment(m, cible, { vitesse: Number(e.currentTarget.value) }), cible)}>
          {#each VITESSES as v (v)}<option value={v}>{String(v).replace('.', ',')}×</option>{/each}
        </select>
      </label>
      <Bouton variante="contour" compact aria-pressed={segCible.muet} onclick={() => modifier(reglerSegment(m, cible, { muet: !segCible.muet }))}><Icon name={segCible.muet ? 'volcoupe' : 'vol'} size={16} />{segCible.muet ? 'Remettre le son' : 'Couper le son'}</Bouton>
      <Bouton variante="contour" compact onclick={basculerSegment} title="{segCible.garde ? 'Retirer' : 'Remettre'} ce passage (Suppr)"><Icon name={segCible.garde ? 'corbeille' : 'actualise'} size={16} />{segCible.garde ? 'Retirer le passage' : 'Remettre le passage'}</Bouton>
      <BoutonIcone icone="gauche" label="Déplacer le passage vers le début" disabled={cible === 0} onclick={() => changer(deplacer(m, cible, cible - 1), cible - 1)} />
      <BoutonIcone icone="droite" label="Déplacer le passage vers la fin" disabled={cible === m.segments.length - 1} onclick={() => changer(deplacer(m, cible, cible + 1), cible + 1)} />
      {#if segCible.garde && saccade(segCible, srcCible, format.ips)}
        <span class="v-tag att ed-saccade" role="status"><Icon name="alerte" size={14} />Image saccadée à cette vitesse : {Math.round(srcCible.ips * segCible.vitesse)} images par seconde au lieu de {format.ips}.</span>
      {/if}
    </div>
  {/if}
  <ul class="ed-raccourcis v-note" aria-label="Raccourcis clavier">
    {#each RACCOURCIS as r (r.libelle)}<li>{#each r.touches as k (k)}<kbd class="v-kbd">{k}</kbd>{/each}<span>{r.libelle}</span></li>{/each}
  </ul>
</div>

{#if ajout}
  {@const trouves = trouverClips(trierClips(disponibles), cherche)}
  <Modal title="Ajouter un clip au montage" onclose={() => (ajout = false)}>
    {#if disponibles.length}
      <ChampRecherche label="Rechercher un clip" placeholder="Nom, jeu ou date" bind:valeur={cherche} />
      <ul class="ed-choix">
        {#each trouves as c (c.chemin)}
          <li><button class="ed-choix-clip" onclick={() => ajouter(c)}>
            <span class="ed-vignette">{#if c.vignette && !sansImage[c.chemin]}<img src={urlFichier(c.vignette)} alt="" loading="lazy" onerror={() => (sansImage[c.chemin] = true)} />{:else}<Icon name="film" size={18} />{/if}</span>
            <span class="ed-choix-textes"><strong class="v-ell">{titreNom(c.nom)}</strong><span class="v-note v-ell">{sousTitreClip(c)}</span></span>
            <span class="v-note">{[c.dureeS && dureeClip(c.dureeS), detailsClip(c, replay.reglages.resolution)].filter(Boolean).join(' · ')}</span>
          </button></li>
        {/each}
      </ul>
      {#if !trouves.length}<p class="v-note" role="status">Aucun clip trouvé. Essaie un autre nom, un autre jeu ou une autre date.</p>{/if}
    {:else}
      <p class="v-note">Tous les clips de la galerie sont déjà dans ce montage.</p>
    {/if}
  </Modal>
{/if}
{#if sortie}
  {@const entier = formatDe(reglerSortie(m, { hauteur: null }), sources)}
  <Modal title="Exporter le montage" onclose={() => (sortie = false)}>
    <div class="ed-sortie">
      <div class="plbls-field plbls-field--large"><span class="plbls-field__label">Résolution</span>
        <Segments mode="radios" label="Résolution" valeur={m.sortie.hauteur} options={[{ valeur: null, label: `Pleine (${entier.hauteur}p)`, titre: `${entier.largeur} × ${entier.hauteur}` }, ...hauteursPossibles(format).map((h) => ({ valeur: h, label: `${h}p` }))]} onchange={(hauteur) => modifier(reglerSortie(m, { hauteur }))} />
      </div>
      <div class="plbls-field plbls-field--large"><span class="plbls-field__label">Images par seconde</span>
        <Segments mode="radios" label="Images par seconde" valeur={format.ips} options={cadencesPossibles(m, sources).map((c) => ({ valeur: c, label: String(c) }))} onchange={(ips) => modifier(reglerSortie(m, { ips }))} />
      </div>
      <p class="v-note">Un nouveau clip de {formaterTemps(finale)}, en {format.largeur} × {format.hauteur}. Tes clips d’origine ne changent pas, et l’export continue si tu quittes cette page.</p>
    </div>
    {#snippet pied()}
      <Bouton variante="contour" icone="envoi" onclick={() => lancer(true)}>Exporter et envoyer</Bouton>
      <Bouton icone="telecharge" onclick={() => lancer(false)}>Exporter</Bouton>
    {/snippet}
  </Modal>
{/if}

<style>
  .ed-page { --haut: 38vh; flex: 1; min-height: 0; overflow: auto; display: flex; flex-direction: column; gap: 14px; padding: 20px 24px 24px; scrollbar-width: thin; }
  .ed-page > * { flex-shrink: 0; }
  @media (max-height: 800px) { .ed-page { --haut: 28vh; gap: 12px; padding-top: 14px; } }
  .ed-page .v-alert { align-items: center; }
  .ed-clips { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .ed-clip { display: flex; align-items: center; gap: 6px; max-width: 340px; min-width: 0; padding: 2px 4px 2px 10px; border-radius: var(--r-p); background: var(--papier-2); color: var(--encre-2); font-size: 13px; cursor: grab; }
  .ed-clip.actif { --gris: var(--encre); background: var(--rose); color: var(--encre); }
  .ed-ecran { display: grid; place-items: center; min-height: 160px; border-radius: var(--r-l); background: #000; overflow: hidden; }
  .ed-cadre { position: relative; overflow: hidden; background: #000; touch-action: none; user-select: none; }
  .ed-toile { position: absolute; }
  .ed-toile video { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: contain; cursor: pointer; }
  .ed-illisible { position: absolute; inset: 0; display: grid; place-items: center; margin: 0; padding: 16px; color: #fff; font-size: 14px; text-align: center; }
  .ed-texte { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; }
  .ed-prise { position: absolute; border-radius: var(--r-xs); cursor: move; touch-action: none; }
  .ed-prise:hover, .ed-prise.choisie { box-shadow: 0 0 0 1px #fff, 0 0 0 2px #000; }
  .ed-prise:focus-visible { outline: none; box-shadow: 0 0 0 2px #fff, 0 0 0 4px var(--rose-fonce); }
  .ed-rogne { position: absolute; box-sizing: border-box; border: 2px solid #fff; box-shadow: 0 0 0 9999px rgb(0 0 0 / 60%); cursor: move; touch-action: none; }
  .ed-rogne:focus-visible { outline: none; border-color: var(--rose-fonce); }
  .ed-coin { position: absolute; right: 2px; bottom: 2px; width: 18px; height: 18px; border: 2px solid #000; border-radius: 50%; background: #fff; cursor: nwse-resize; touch-action: none; }
  .ed-barre, .ed-panneau { display: flex; flex-wrap: wrap; align-items: center; gap: 10px 20px; }
  .ed-panneau { gap: 10px 16px; padding: 10px 14px; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); }
  .ed-panneau label { display: flex; align-items: center; gap: 6px; font-size: 13px; color: var(--gris); }
  .ed-panneau .plbls-select { min-height: 32px; }
  .ed-panneau .plbls-input { width: 92px; min-height: 32px; padding: 4px 8px; font-size: 13px; }
  .ed-panneau .ed-large { flex: 1 1 260px; }
  .ed-panneau textarea { flex: 1; min-height: 44px; padding: 6px 10px; font-size: 13px; resize: vertical; }
  .ed-panneau input[type='color'] { width: 36px; height: 32px; padding: 0; border: 1px solid var(--trait-fort); border-radius: var(--r-xs); background: none; }
  .ed-quoi { max-width: 260px; font-size: 13px; font-weight: 600; }
  .ed-saccade { height: auto; min-height: 20px; padding: 3px 7px; white-space: normal; }
  .ed-groupe { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
  .ed-temps { margin-left: 8px; font-size: 14px; color: var(--gris); white-space: nowrap; }
  .ed-temps b { color: var(--encre); }
  .ed-saisies { margin-left: auto; gap: 12px; }
  .ed-heure { position: relative; }
  .ed-heure label { display: flex; align-items: center; gap: 6px; font-size: 13px; color: var(--gris); }
  .ed-heure input { width: 92px; min-height: 32px; padding: 4px 8px; font-size: 13px; }
  .ed-fausse { display: block; margin-top: 4px; color: var(--danger); font-size: 13px; }
  .ed-table { display: grid; grid-template-columns: minmax(220px, 280px) minmax(320px, 1fr); border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); overflow-x: auto; }
  .ed-noms { display: flex; flex-direction: column; border-right: 1px solid var(--trait); }
  .ed-nom { display: flex; align-items: center; gap: 8px; padding: 0 12px; min-width: 0; font-size: 13px; }
  .ed-table { --regle: 28px; --piste: 52px; --texte: 30px; }
  .ed-h-regle { height: var(--regle); }
  .ed-h-piste { height: var(--piste); border-top: 1px solid var(--trait); }
  .ed-h-texte { height: var(--texte); border-top: 1px solid var(--trait); }
  .ed-piste { width: 44px; flex: none; }
  .ed-nom input[type='range'] { flex: 1; min-width: 60px; }
  .ed-pct { width: 46px; flex: none; text-align: right; color: var(--gris); }
  .ed-nom-texte { display: flex; align-items: center; gap: 6px; min-width: 0; max-width: 100%; padding: 2px 8px; border: 0; border-radius: var(--r-xs); background: none; color: inherit; font: inherit; cursor: pointer; }
  .ed-nom-texte[aria-pressed='true'] { background: var(--rose); color: var(--encre); }
  .ed-nom-texte:focus-visible { outline: none; box-shadow: var(--anneau-in); }
  .ed-ligne { position: relative; min-width: 0; margin: 0 10px; touch-action: none; user-select: none; }
  .ed-regle { display: flex; align-items: center; justify-content: space-between; color: var(--gris); cursor: ew-resize; }
  .ed-regle:focus-visible { outline: none; box-shadow: var(--anneau-in); }
  .ed-segments, .ed-intervalles { position: relative; }
  .ed-segment { position: absolute; top: 8px; bottom: 8px; z-index: 1; display: flex; align-items: center; justify-content: center; gap: 4px; overflow: hidden; padding: 0; border: 1px solid var(--surface); border-radius: var(--r-xs); background: var(--rose); color: var(--encre); font-size: var(--t-min); cursor: pointer; }
  .ed-segment.raccord { border-left: 3px solid var(--encre); }
  .ed-segment.retire { background: repeating-linear-gradient(135deg, var(--papier-3) 0 6px, var(--papier-2) 6px 12px); }
  .ed-segment[aria-pressed='true'] { box-shadow: 0 0 0 2px var(--encre); z-index: 2; }
  .ed-segment:focus-visible { outline: none; box-shadow: var(--anneau-in); z-index: 2; }
  .ed-poignee { position: absolute; top: 2px; bottom: 2px; z-index: 3; width: 12px; border-radius: var(--r-xs); background: var(--encre); cursor: ew-resize; touch-action: none; }
  .ed-poignee.debut { transform: translateX(-100%); }
  .ed-poignee:focus-visible { outline: none; box-shadow: var(--halo); }
  .ed-onde { position: relative; cursor: ew-resize; color: var(--encre-2); }
  .ed-onde svg, .ed-onde span { position: absolute; top: 6px; height: 40px; }
  .ed-onde span { display: flex; align-items: center; padding: 0 6px; }
  .ed-onde path { fill: none; stroke: currentColor; stroke-width: 1; vector-effect: non-scaling-stroke; }
  .ed-onde svg.muette { color: var(--gris-2); opacity: 0.5; }
  .ed-intervalle { position: absolute; top: 5px; bottom: 5px; min-width: 6px; border-radius: var(--r-xs); background: var(--encre-2); cursor: grab; touch-action: none; }
  .ed-intervalle.choisi { background: var(--rose-fonce); }
  .ed-intervalle:focus-visible { outline: none; box-shadow: var(--halo); }
  .ed-bord { position: absolute; top: 0; bottom: 0; width: 8px; cursor: ew-resize; touch-action: none; }
  .ed-bord.debut { left: 0; }
  .ed-bord.fin { right: 0; }
  .ed-hors { position: absolute; top: calc(var(--regle) + var(--piste)); background: color-mix(in srgb, var(--surface) 72%, transparent); pointer-events: none; }
  .ed-retrait { position: absolute; top: var(--regle); z-index: 2; background: repeating-linear-gradient(135deg, var(--papier-3) 0 6px, var(--papier-2) 6px 12px); opacity: 0.85; pointer-events: none; }
  .ed-tete { position: absolute; top: 0; bottom: 0; z-index: 4; width: 2px; margin-left: -1px; background: var(--danger); pointer-events: none; }
  .ed-raccourcis { display: flex; flex-wrap: wrap; gap: 6px 18px; margin: 0; padding: 0; list-style: none; }
  .ed-raccourcis li { display: flex; align-items: center; gap: 4px; }
  .ed-raccourcis span { margin-left: 2px; }
  .ed-choix { display: flex; flex-direction: column; gap: 4px; max-height: 50vh; margin: 12px 0 0; padding: 0; overflow: auto; list-style: none; }
  .ed-choix-clip { display: flex; align-items: center; gap: 10px; width: 100%; padding: 10px 12px; border: 0; border-radius: var(--r); background: none; color: inherit; font: inherit; text-align: left; cursor: pointer; }
  .ed-choix-clip:hover { background: var(--papier-2); }
  .ed-choix-clip:focus-visible { outline: none; box-shadow: var(--anneau-in); }
  .ed-choix-textes { display: flex; flex: 1; flex-direction: column; min-width: 0; }
  .ed-vignette { display: grid; flex: none; place-items: center; width: 88px; aspect-ratio: 16 / 9; border-radius: var(--r-xs); background: var(--papier-2); color: var(--gris); overflow: hidden; }
  .ed-vignette img { width: 100%; height: 100%; object-fit: cover; }
  .ed-sortie { display: flex; flex-direction: column; align-items: flex-start; gap: 14px; }
  .ed-sortie .plbls-field { align-self: stretch; }
</style>
