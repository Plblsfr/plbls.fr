<script lang="ts">
  import { flushSync, tick, untrack } from 'svelte'
  import Icon from '../../components/Icon.svelte'
  import { menuFrom, type MenuItem } from '../../lib/ctxmenu.svelte'
  import GriffonImage from './GriffonImage.svelte'
  import { aDuTexte, blocVide, CALLOUTS, canonique, ecrire, lire, raccourci, type Bloc, type ContenuBloc, type TypeBloc } from './format'
  import { rendreBloc, rendreBrut } from './rendu'

  export interface Inclusion { titre: string; apercu: string; href: string }
  export interface Apercu { title: string; description?: string; site?: string }

  let {
    contenu,
    lectureSeule = false,
    onchange,
    existe,
    image,
    inclusion,
    joindre,
    apercu,
    titres = [],
  }: {
    contenu: string
    lectureSeule?: boolean
    onchange: (md: string) => void
    existe: (titre: string) => boolean
    image: (src: string) => Promise<string | null>
    inclusion: (titre: string) => Inclusion | null
    joindre: (f: File) => Promise<string | null>
    apercu: (url: string) => Promise<Apercu | null>
    titres?: string[]
  } = $props()

  const depart = (md: string) => {
    const b = lire(md)
    return b.length ? b : [blocVide()]
  }

  const initial = untrack(() => contenu)
  let blocs = $state<Bloc[]>(depart(initial))
  let dernier = initial
  let actif = $state<string | null>(null)
  let racine = $state<HTMLElement>()
  let choixFichier = $state<HTMLInputElement>()
  let cibleFichier: number | null = null
  const apercus = new Map<string, Promise<Apercu | null>>()
  const replis = $state<Record<string, boolean>>({})
  let commande = $state<{ id: string; filtre: string; index: number } | null>(null)
  const liste = `titres-${Math.random().toString(36).slice(2)}`

  $effect(() => {
    const c = contenu
    if (c !== dernier) {
      dernier = c
      blocs = depart(c)
    }
  })

  const ENLISTE = new Set<TypeBloc>(['puce', 'numero', 'tache'])
  const MULTILIGNE = new Set<TypeBloc>(['code', 'citation', 'callout', 'brut'])
  const enListe = (b: ContenuBloc) => ENLISTE.has(b.type)

  function publier() {
    const md = ecrire(blocs)
    if (md === dernier) return
    dernier = md
    onchange(md)
  }

  function maj(i: number, champs: Record<string, unknown>) {
    blocs[i] = { ...blocs[i], ...champs } as Bloc
    publier()
  }

  function remplacer(i: number, nouveau: ContenuBloc | Bloc) {
    blocs[i] = { ...nouveau, id: 'id' in nouveau ? nouveau.id : blocs[i].id } as Bloc
    publier()
  }

  function inserer(i: number, ...nouveaux: Bloc[]) {
    blocs.splice(i, 0, ...nouveaux)
    publier()
  }

  function supprimer(i: number) {
    blocs.splice(i, 1)
    if (!blocs.length) blocs.push(blocVide())
    publier()
  }

  function deplacer(i: number, sens: -1 | 1) {
    const j = i + sens
    if (j < 0 || j >= blocs.length) return
    const [b] = blocs.splice(i, 1)
    blocs.splice(j, 0, b)
    publier()
    focaliser(b.id)
  }

  function focaliser(id: string, pos: number | 'debut' | 'fin' = 'fin') {
    flushSync(() => { actif = id })
    const zone = racine?.querySelector<HTMLElement>(`[data-bloc="${id}"]`)
    const t = zone?.querySelector<HTMLTextAreaElement | HTMLInputElement>('[data-principal]')
    if (!t) { zone?.querySelector<HTMLElement>('[data-focus]')?.focus(); return }
    t.focus()
    const p = pos === 'fin' ? t.value.length : pos === 'debut' ? 0 : pos
    t.setSelectionRange(p, p)
  }

  export function insererTexte(texte: string) {
    if (lectureSeule || !texte) return
    let i = blocs.findIndex((b) => b.id === actif)
    if (i < 0) i = blocs.length - 1
    const b = blocs[i]
    if (b && b.type === 'paragraphe' && !b.texte.trim()) {
      maj(i, { texte })
      focaliser(b.id)
      return
    }
    if (b && aDuTexte(b) && b.type !== 'code' && b.type !== 'brut' && actif === b.id) {
      maj(i, { texte: b.texte ? `${b.texte.replace(/\s+$/, '')} ${texte}` : texte })
      focaliser(b.id)
      return
    }
    const n = { ...blocVide(), texte } as Bloc
    inserer(i + 1, n)
    focaliser(n.id)
  }

  function quitter(e: FocusEvent, i: number) {
    const vers = e.relatedTarget as Node | null
    const zone = e.currentTarget as HTMLElement
    if (vers && zone.contains(vers)) return
    const id = blocs[i]?.id
    if (commande?.id === id) commande = null
    if (actif === id) actif = null
    const b = blocs[i]
    if (!b) return
    const c = canonique([b])
    if (c.length !== 1 || JSON.stringify(c[0]) !== JSON.stringify(b)) {
      blocs.splice(i, 1, ...(c.length ? c : (blocs.length > 1 ? [] : [blocVide()])))
      publier()
    }
  }

  function suivantDe(b: Bloc): Bloc {
    if (b.type === 'puce' || b.type === 'numero' || b.type === 'tache') return blocVide(b.type, b)
    return blocVide()
  }

  const TYPES: { type: TypeBloc; label: string; niveau?: number }[] = [
    { type: 'paragraphe', label: 'Texte' },
    { type: 'titre', label: 'Titre 1', niveau: 1 },
    { type: 'titre', label: 'Titre 2', niveau: 2 },
    { type: 'titre', label: 'Titre 3', niveau: 3 },
    { type: 'puce', label: 'Liste à puces' },
    { type: 'numero', label: 'Liste numérotée' },
    { type: 'tache', label: 'Tâche' },
    { type: 'citation', label: 'Citation' },
    { type: 'callout', label: 'Encadré' },
    { type: 'code', label: 'Code' },
    { type: 'separateur', label: 'Séparateur' },
    { type: 'image', label: 'Image ou PDF…' },
    { type: 'inclusion', label: 'Inclure une note' },
    { type: 'lien', label: 'Lien web avec aperçu' },
  ]

  function transformer(i: number, type: TypeBloc, niveau?: number) {
    const b = blocs[i]
    if (type === 'image') { cibleFichier = i; choixFichier?.click(); return }
    commande = null
    const texte = aDuTexte(b) ? b.texte.replace(/^\/\S*$/, '') : ''
    const n = blocVide(type) as Bloc & { texte?: string; niveau?: number }
    if ('texte' in n && type !== 'code') n.texte = texte
    if (type === 'code') (n as { texte: string }).texte = texte
    if (type === 'titre' && niveau) n.niveau = niveau
    remplacer(i, { ...n, id: b.id })
    if (type === 'separateur') {
      const p = blocVide()
      inserer(i + 1, p)
      focaliser(p.id)
    } else focaliser(b.id)
  }

  const sansAccent = (t: string) => t.toLowerCase().normalize('NFD').replace(/\p{Diacritic}/gu, '')
  const choix = $derived.by(() => {
    if (!commande) return []
    const f = sansAccent(commande.filtre)
    return TYPES.map((t) => ({ t, k: sansAccent(t.label).indexOf(f) })).filter((x) => x.k >= 0).sort((a, b) => a.k - b.k).map((x) => x.t)
  })

  function choisir(i: number, k: number) {
    const t = choix[k]
    if (t) transformer(i, t.type, t.niveau)
  }

  function menuBloc(el: Element, i: number) {
    const items: MenuItem[] = [
      { label: 'Monter', run: () => deplacer(i, -1) },
      { label: 'Descendre', run: () => deplacer(i, 1) },
      ...TYPES.filter((t) => t.type !== 'image' && t.type !== 'separateur').map((t, k) => ({ label: `En ${t.label.toLowerCase()}`, sep: k === 0, run: () => transformer(i, t.type, t.niveau) })),
      { label: 'Supprimer le bloc', danger: true, sep: true, run: () => supprimer(i) },
    ]
    menuFrom(el, items)
  }

  function envelopper(t: HTMLTextAreaElement, i: number, avant: string, apres = avant) {
    const { selectionStart: d, selectionEnd: f, value: v } = t
    const nouveau = `${v.slice(0, d)}${avant}${v.slice(d, f)}${apres}${v.slice(f)}`
    maj(i, { texte: nouveau })
    void tick().then(() => t.setSelectionRange(d + avant.length, f + avant.length))
  }

  function touche(e: KeyboardEvent, i: number) {
    const t = e.currentTarget as HTMLTextAreaElement
    const b = blocs[i]
    if (!b || !aDuTexte(b)) return
    const mod = e.ctrlKey || e.metaKey
    if (commande?.id === b.id && choix.length) {
      const n = choix.length
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); commande.index = (commande.index + (e.key === 'ArrowDown' ? 1 : n - 1)) % n; return }
      if ((e.key === 'Enter' || e.key === 'Tab') && !e.isComposing) { e.preventDefault(); choisir(i, Math.min(commande.index, n - 1)); return }
      if (e.key === 'Escape') { e.preventDefault(); commande = null; return }
    }
    if (mod && !e.shiftKey && (e.key === 'b' || e.key === 'B')) { e.preventDefault(); envelopper(t, i, '**'); return }
    if (mod && !e.shiftKey && (e.key === 'i' || e.key === 'I')) { e.preventDefault(); envelopper(t, i, '_'); return }
    if (mod && (e.key === 'k' || e.key === 'K')) { e.preventDefault(); envelopper(t, i, '[[', ']]'); return }
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      if (MULTILIGNE.has(b.type) && !mod) return
      e.preventDefault()
      if (enListe(b) && !t.value && 'niveau' in b) {
        if (b.niveau > 0) maj(i, { niveau: b.niveau - 1 })
        else remplacer(i, { type: 'paragraphe', texte: '' })
        focaliser(b.id)
        return
      }
      const avant = MULTILIGNE.has(b.type) ? t.value : t.value.slice(0, t.selectionStart)
      const apres = MULTILIGNE.has(b.type) ? '' : t.value.slice(t.selectionEnd)
      maj(i, { texte: avant })
      const n = suivantDe(b) as Bloc & { texte: string }
      n.texte = apres
      inserer(i + 1, n)
      focaliser(n.id, 'debut')
      return
    }
    if (e.key === 'Tab' && enListe(b) && 'niveau' in b) {
      e.preventDefault()
      maj(i, { niveau: Math.max(0, Math.min(8, b.niveau + (e.shiftKey ? -1 : 1))) })
      focaliser(b.id, t.selectionStart)
      return
    }
    if (e.key === 'Tab' && b.type === 'code' && !e.shiftKey) { e.preventDefault(); envelopper(t, i, '  ', ''); return }
    const auDebut = t.selectionStart === 0 && t.selectionEnd === 0
    if (e.key === 'Backspace' && auDebut) {
      if (b.type !== 'paragraphe' && b.type !== 'code' && b.type !== 'brut') {
        e.preventDefault()
        remplacer(i, { type: 'paragraphe', texte: b.texte })
        focaliser(b.id, 'debut')
        return
      }
      if (b.type === 'paragraphe' && i > 0) {
        e.preventDefault()
        const p = blocs[i - 1]
        if (aDuTexte(p) && p.type !== 'code' && p.type !== 'brut') {
          const pos = p.texte.length
          maj(i - 1, { texte: p.texte + b.texte })
          supprimer(i)
          focaliser(p.id, pos)
        } else if (!b.texte) {
          supprimer(i)
          focaliser(p.id)
        } else supprimer(i - 1)
        return
      }
    }
    if (e.key === 'ArrowUp' && !t.value.slice(0, t.selectionStart).includes('\n') && i > 0) { e.preventDefault(); focaliser(blocs[i - 1].id, 'fin'); return }
    if (e.key === 'ArrowDown' && !t.value.slice(t.selectionEnd).includes('\n') && i < blocs.length - 1) { e.preventDefault(); focaliser(blocs[i + 1].id, 'debut'); return }
    if (e.key === 'Escape') { e.preventDefault(); t.blur() }
  }

  function saisie(e: Event, i: number) {
    const t = e.currentTarget as HTMLTextAreaElement
    const b = blocs[i]
    if (!b) return
    const v = t.value
    if (b.type === 'paragraphe') {
      const m = /^\/([^\s/]*)$/.exec(v)
      commande = m ? { id: b.id, filtre: m[1], index: 0 } : null
      if (m) { maj(i, { texte: v }); return }
      const r = raccourci({ ...b, texte: v })
      if (r) {
        remplacer(i, r)
        focaliser(b.id, aDuTexte(r) ? r.texte.length : 'fin')
        return
      }
    }
    maj(i, { texte: v })
  }

  async function coller(e: ClipboardEvent, i: number) {
    const fichiers = [...(e.clipboardData?.files ?? [])]
    if (fichiers.length) {
      e.preventDefault()
      await joindreFichiers(fichiers, i + 1)
      return
    }
    const texte = e.clipboardData?.getData('text/plain') ?? ''
    const b = blocs[i]
    if (!b || b.type !== 'paragraphe' || !/\n\s*\n|^\s*(#{1,6} |[-*+] |\d+[.)] |> |```|~~~|\|)/m.test(texte)) return
    e.preventDefault()
    const t = e.currentTarget as HTMLTextAreaElement
    const avant = t.value.slice(0, t.selectionStart)
    const apres = t.value.slice(t.selectionEnd)
    const colles = lire(texte)
    if (!colles.length) return
    maj(i, { texte: avant })
    const suite = apres ? [{ ...blocVide(), texte: apres } as Bloc] : []
    inserer(i + 1, ...colles, ...suite)
    if (!avant) supprimer(i)
    focaliser(colles[colles.length - 1].id)
  }

  async function joindreFichiers(fichiers: File[], position: number) {
    let p = position
    for (const f of fichiers) {
      const src = await joindre(f)
      if (!src) continue
      const n: Bloc = { ...blocVide('image'), alt: f.type === 'application/pdf' ? f.name : f.name.replace(/\.[^.]+$/, ''), src } as Bloc
      inserer(p, n)
      p++
    }
  }

  function fichiersChoisis(e: Event) {
    const input = e.currentTarget as HTMLInputElement
    const fichiers = [...(input.files ?? [])]
    input.value = ''
    const i = cibleFichier
    cibleFichier = null
    if (i === null || !fichiers.length) return
    const b = blocs[i]
    const vide = b && b.type === 'paragraphe' && (!b.texte || b.texte === '/')
    if (vide) supprimer(i)
    void joindreFichiers(fichiers, vide ? i : i + 1)
  }

  function deposer(e: DragEvent) {
    if (lectureSeule) return
    const fichiers = [...(e.dataTransfer?.files ?? [])]
    if (!fichiers.length) return
    e.preventDefault()
    const i = blocs.findIndex((b) => b.id === actif)
    void joindreFichiers(fichiers, i < 0 ? blocs.length : i + 1)
  }

  function cliquer(e: MouseEvent, b: Bloc) {
    if (lectureSeule || actif === b.id) return
    if ((e.target as HTMLElement).closest('a, input, button, textarea')) return
    focaliser(b.id)
  }

  function presser(e: MouseEvent, b: Bloc) {
    const cible = e.target as HTMLElement
    if (cible.closest('a')) { e.preventDefault(); return }
    if (lectureSeule || actif === b.id || cible.closest('input, button, textarea')) return
    e.preventDefault()
    focaliser(b.id)
  }

  function entrer(e: FocusEvent, b: Bloc) {
    if (actif === b.id) return
    const cible = e.target as HTMLElement
    if (!lectureSeule && aDuTexte(b) && cible.matches('[data-focus]')) focaliser(b.id)
    else actif = b.id
  }

  function toucheNonTexte(e: KeyboardEvent, i: number) {
    if (e.target !== e.currentTarget) return
    if (e.key === 'Backspace' || e.key === 'Delete') {
      e.preventDefault()
      const voisin = blocs[i - 1] ?? blocs[i + 1]
      supprimer(i)
      if (voisin) focaliser(voisin.id)
    } else if (e.key === 'Enter') {
      e.preventDefault()
      const n = blocVide()
      inserer(i + 1, n)
      focaliser(n.id)
    } else if (e.key === 'ArrowUp' && i > 0) { e.preventDefault(); focaliser(blocs[i - 1].id) }
    else if (e.key === 'ArrowDown' && i < blocs.length - 1) { e.preventDefault(); focaliser(blocs[i + 1].id, 'debut') }
  }

  function apercuDe(url: string) {
    let p = apercus.get(url)
    if (!p) { p = apercu(url).catch(() => null); apercus.set(url, p) }
    return p
  }

  type Entree = { actif: boolean; role?: string; touche?: (e: KeyboardEvent) => void }
  const entree = (n: HTMLElement, o: Entree) => {
    let courant = o
    const appliquer = (x: Entree) => {
      courant = x
      if (x.actif) n.tabIndex = 0
      else n.removeAttribute('tabindex')
      if (x.role && x.actif) n.setAttribute('role', x.role)
      else if (x.role) n.removeAttribute('role')
    }
    const touche = (e: KeyboardEvent) => { if (courant.actif) courant.touche?.(e) }
    appliquer(o)
    n.addEventListener('keydown', touche)
    return { update: appliquer, destroy: () => n.removeEventListener('keydown', touche) }
  }

  const ajusteur = (t: HTMLTextAreaElement) => {
    const ajuster = () => { t.style.height = 'auto'; t.style.height = `${t.scrollHeight}px` }
    ajuster()
    t.addEventListener('input', ajuster)
    return { destroy: () => t.removeEventListener('input', ajuster), update: ajuster }
  }

  const echeanceDepassee = (d: string) => !!d && d < new Date().toISOString().slice(0, 10)
  const libelleCallout = (g: string) => CALLOUTS.find((c) => c.genre === g)?.label ?? g
  const replie = (b: Bloc) => b.type === 'callout' && b.repli !== '' && (replis[b.id] ?? b.repli === '-')
  const enEdition = (b: Bloc) => !lectureSeule && actif === b.id
  const vide = (b: Bloc) => aDuTexte(b) && !b.texte
  const indication = (b: Bloc, i: number) => (b.type === 'paragraphe' ? (blocs.length === 1 && i === 0 ? 'Écrire, ou « / » pour choisir un bloc' : '« / » pour choisir un bloc') : b.type === 'titre' ? 'Titre' : b.type === 'tache' ? 'Tâche' : b.type === 'code' ? 'Code' : '')
</script>

<input bind:this={choixFichier} type="file" accept="image/png,image/jpeg,image/gif,image/webp,application/pdf" multiple hidden onchange={fichiersChoisis} />
<datalist id={liste}>{#each titres as t (t)}<option value={t}></option>{/each}</datalist>

{#snippet texte(b: Bloc & { texte: string }, i: number, classe = '')}
  <textarea
    data-principal
    class="grf-ta {classe}"
    rows="1"
    value={b.texte}
    placeholder={indication(b, i)}
    aria-label={b.type === 'titre' ? `Titre de niveau ${'niveau' in b ? b.niveau : 1}` : 'Bloc de texte'}
    spellcheck={b.type !== 'code'}
    use:ajusteur
    oninput={(e) => saisie(e, i)}
    onkeydown={(e) => touche(e, i)}
    onpaste={(e) => void coller(e, i)}
  ></textarea>
{/snippet}

{#snippet rendu(t: string)}{@html rendreBloc(t, existe)}{/snippet}

<div class="grf-editeur" class:grf-lecture={lectureSeule} bind:this={racine} role="presentation" ondragover={(e) => { if (!lectureSeule && e.dataTransfer?.types.includes('Files')) e.preventDefault() }} ondrop={deposer}>
  {#each blocs as b, i (b.id)}
    {@const edition = enEdition(b)}
    <div class="grf-bloc" data-bloc={b.id} data-type={b.type} class:grf-actif={edition} onfocusin={(e) => entrer(e, b)} onfocusout={(e) => quitter(e, i)} role="presentation">
      {#if !lectureSeule}
        <button class="grf-poignee" type="button" aria-label="Options du bloc" tabindex="-1" onclick={(e) => menuBloc(e.currentTarget, i)}><Icon name="poignee" size={14} /></button>
      {/if}
      <div class="grf-bloc-corps" style:--niveau={'niveau' in b && enListe(b) ? b.niveau : 0} onclick={(e) => cliquer(e, b)} onmousedown={(e) => presser(e, b)} role="presentation">
        {#if b.type === 'tache'}
          <input class="grf-coche" type="checkbox" checked={b.fait} disabled={lectureSeule} aria-label={b.fait ? 'Tâche faite' : 'Tâche à faire'} onchange={() => maj(i, { fait: !b.fait })} />
        {:else if b.type === 'puce'}
          <span class="grf-marque" aria-hidden="true">{b.niveau % 3 === 0 ? '•' : b.niveau % 3 === 1 ? '◦' : '▪'}</span>
        {:else if b.type === 'numero'}
          <span class="grf-marque grf-num" aria-hidden="true">{b.numero}{b.delim}</span>
        {/if}

        {#if b.type === 'separateur'}
          <div class="grf-hr" data-focus aria-label="Séparateur" use:entree={{ actif: !lectureSeule, role: 'button', touche: (e) => toucheNonTexte(e, i) }}></div>
        {:else if b.type === 'image'}
          <figure class="grf-figure" data-focus use:entree={{ actif: !lectureSeule, role: 'button', touche: (e) => toucheNonTexte(e, i) }}>
            {#if b.src.startsWith('griffon:') && /\.pdf$/i.test(b.alt)}
              <span class="grf-pdf"><Icon name="file" size={18} />{b.alt}</span>
            {:else}
              <GriffonImage src={b.src} alt={b.alt} charger={image} />
            {/if}
            {#if edition}
              <figcaption class="grf-legende"><input value={b.alt} placeholder="Légende" aria-label="Légende de l’image" oninput={(e) => maj(i, { alt: e.currentTarget.value })} /></figcaption>
            {:else if b.alt}<figcaption class="grf-legende">{b.alt}</figcaption>{/if}
          </figure>
        {:else if b.type === 'inclusion'}
          {@const n = b.cible ? inclusion(b.cible) : null}
          <div class="grf-inclusion" data-focus use:entree={{ actif: !lectureSeule && !edition, role: 'button', touche: (e) => toucheNonTexte(e, i) }}>
            {#if edition}
              <input data-principal list={liste} value={b.cible} placeholder="Titre de la note à inclure" aria-label="Note incluse" oninput={(e) => maj(i, { cible: e.currentTarget.value })} />
            {/if}
            {#if n}
              <a class="grf-inclusion-tete" href={n.href}><Icon name="file" size={16} />{n.titre}</a>
              <p class="grf-inclusion-texte">{n.apercu || 'Note vide'}</p>
            {:else if b.cible}
              <span class="grf-absent">Aucune note « {b.cible} »</span>
            {/if}
          </div>
        {:else if b.type === 'lien'}
          <div class="grf-carte" data-focus use:entree={{ actif: !lectureSeule && !edition, role: 'button', touche: (e) => toucheNonTexte(e, i) }}>
            {#if edition}
              <input data-principal type="url" value={b.url} placeholder="https://…" aria-label="Adresse du lien" oninput={(e) => maj(i, { url: e.currentTarget.value.trim() })} />
            {/if}
            {#if /^https?:\/\/\S+$/.test(b.url)}
              {#await apercuDe(b.url)}
                <a href={b.url} target="_blank" rel="noopener noreferrer nofollow">{b.url}</a>
              {:then a}
                <a class="grf-carte-lien" href={b.url} target="_blank" rel="noopener noreferrer nofollow">
                  <strong>{a?.title || b.url}</strong>
                  {#if a?.description}<span>{a.description}</span>{/if}
                  <small>{a?.site || new URL(b.url).hostname}</small>
                </a>
              {/await}
            {/if}
          </div>
        {:else if b.type === 'code'}
          {#if edition}
            <div class="grf-code">
              <input class="grf-langue" value={b.langue} placeholder="langage" aria-label="Langage" oninput={(e) => maj(i, { langue: e.currentTarget.value.replace(/\s/g, '') })} />
              {@render texte(b, i, 'grf-ta-code')}
            </div>
          {:else}
            <pre class="grf-code" data-focus use:entree={{ actif: !lectureSeule }}><code>{b.texte}</code></pre>
          {/if}
        {:else if b.type === 'callout'}
          <aside class="grf-callout" data-genre={b.genre}>
            <header class="grf-callout-tete">
              {#if edition}
                <button type="button" class="grf-callout-genre" onclick={(e) => menuFrom(e.currentTarget, CALLOUTS.map((c) => ({ label: c.label, checked: c.genre === b.genre, run: () => maj(i, { genre: c.genre }) })))}>{libelleCallout(b.genre)}</button>
                <input value={b.titre} placeholder="Titre de l’encadré" aria-label="Titre de l’encadré" oninput={(e) => maj(i, { titre: e.currentTarget.value })} />
                <button type="button" class="grf-ib-mini" aria-label={b.repli ? 'Ne plus replier' : 'Rendre repliable'} title={b.repli === '' ? 'Rendre repliable' : b.repli === '-' ? 'Replié par défaut' : 'Déplié par défaut'} onclick={() => maj(i, { repli: b.repli === '' ? '-' : b.repli === '-' ? '+' : '' })}><Icon name={b.repli ? 'bas' : 'minus'} size={14} /></button>
              {:else}
                <strong>{b.titre || libelleCallout(b.genre)}</strong>
                {#if b.repli}
                  <button type="button" class="grf-ib-mini" aria-expanded={!replie(b)} aria-label={replie(b) ? 'Déplier' : 'Replier'} onclick={() => (replis[b.id] = !replie(b))}><Icon name={replie(b) ? 'droite' : 'bas'} size={14} /></button>
                {/if}
              {/if}
            </header>
            {#if edition}{@render texte(b, i)}
            {:else if !replie(b) && b.texte}<div class="grf-rendu" data-focus use:entree={{ actif: !lectureSeule }}>{@render rendu(b.texte)}</div>{/if}
          </aside>
        {:else if b.type === 'brut'}
          {#if edition}{@render texte(b, i, 'grf-ta-code')}
          {:else}<div class="grf-brut" data-focus use:entree={{ actif: !lectureSeule }}>{@html rendreBrut(b.texte)}</div>{/if}
        {:else if aDuTexte(b)}
          {#if edition || (!lectureSeule && vide(b))}
            {@render texte(b, i, b.type === 'titre' ? `grf-t${Math.min(b.niveau, 4)}` : b.type === 'citation' ? 'grf-ta-citation' : '')}
          {:else if b.type === 'titre'}
            <svelte:element this={`h${Math.min(b.niveau + 1, 6)}`} class="grf-titre grf-t{Math.min(b.niveau, 4)}" data-focus use:entree={{ actif: !lectureSeule }}>{@render rendu(b.texte)}</svelte:element>
          {:else if b.type === 'citation'}
            <blockquote class="grf-citation" data-focus use:entree={{ actif: !lectureSeule }}>{@render rendu(b.texte)}</blockquote>
          {:else}
            <div class="grf-rendu" class:grf-fait={b.type === 'tache' && b.fait} data-focus use:entree={{ actif: !lectureSeule }}>{@render rendu(b.texte)}</div>
          {/if}
          {#if b.type === 'tache'}
            {#if edition}
              <input class="grf-echeance" type="date" value={b.echeance} aria-label="Échéance" onchange={(e) => maj(i, { echeance: e.currentTarget.value })} />
            {:else if b.echeance}
              <span class="grf-echeance-puce" class:grf-retard={!b.fait && echeanceDepassee(b.echeance)}><Icon name="calendar" size={12} />{new Date(`${b.echeance}T12:00:00`).toLocaleDateString('fr-FR', { day: 'numeric', month: 'short' })}</span>
            {/if}
          {/if}
        {/if}
      </div>
      {#if commande?.id === b.id && edition && choix.length}
        <ul class="grf-commandes" role="listbox" aria-label="Type de bloc">
          {#each choix as t, k (t.label)}
            <li role="presentation"><button type="button" role="option" tabindex="-1" aria-selected={k === commande.index} class:grf-choisi={k === commande.index} onmousedown={(e) => e.preventDefault()} onclick={() => choisir(i, k)}>{t.label}</button></li>
          {/each}
        </ul>
      {/if}
    </div>
  {/each}
  {#if !lectureSeule}
    <button type="button" class="grf-fin" aria-label="Ajouter un bloc à la fin" onclick={() => {
      const d = blocs[blocs.length - 1]
      if (d && d.type === 'paragraphe' && !d.texte) { focaliser(d.id); return }
      const n = blocVide()
      inserer(blocs.length, n)
      focaliser(n.id)
    }}></button>
  {/if}
</div>
