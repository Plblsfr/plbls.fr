<script lang="ts">
  import { tick } from 'svelte'
  import Icon from './Icon.svelte'
  import { arrondirMinute, composer, dansBornes, debutSemaine, decalerJour, decalerMois, grilleMois, heureIso, isoDe, JOURS_COURTS, libelleJourLong, libelleValeur, lireHeure, lireJour, MOIS, minutesProposees, placerSous, type TypeDate } from '../lib/calendrier'

  type Props = { value?: string; type?: TypeDate; id?: string; label?: string; required?: boolean; disabled?: boolean; min?: string; max?: string; pas?: number; placeholder?: string; class?: string; format?: (valeur: string) => string; onchange?: (valeur: string) => void }
  let { value = $bindable(''), type = 'date', id, label, required = false, disabled = false, min, max, pas = 5, placeholder, class: classe = '', format, onchange }: Props = $props()

  const uid = $props.id()
  const HEURES = Array.from({ length: 24 }, (_, h) => h)
  const DEPLACEMENTS: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 }
  const natif = typeof HTMLElement !== 'undefined' && 'popover' in HTMLElement.prototype

  let bouton = $state<HTMLButtonElement>()
  let pop = $state<HTMLElement>()
  let ouvert = $state(false)
  let curseur = $state('')
  let aujourdhui = $state(isoDe(new Date()))

  const avecJour = $derived(type !== 'time')
  const avecHeure = $derived(type !== 'date')
  const jour = $derived(avecJour && lireJour(value) ? value.slice(0, 10) : '')
  const heureLue = $derived(avecHeure ? lireHeure(value) : null)
  const heure = $derived(heureLue ? heureIso(heureLue.h, heureLue.min) : '')
  const vue = $derived(lireJour(curseur) ?? lireJour(aujourdhui)!)
  const grille = $derived(grilleMois(vue.a, vue.m))
  const minutes = $derived(minutesProposees(pas, heureLue?.min))
  const texte = $derived(value && format ? format(value) : libelleValeur(type, value))
  const titre = $derived(type === 'time' ? 'Choisir une heure' : type === 'date' ? 'Choisir une date' : 'Choisir une date et une heure')

  const deux = (n: number) => String(n).padStart(2, '0')

  function heureParDefaut() {
    const d = new Date()
    const r = arrondirMinute(d.getMinutes(), pas)
    return heureIso((d.getHours() + (r.heureEnPlus ? 1 : 0)) % 24, r.min)
  }

  function ecrire(v: string) {
    if (v === value) return
    value = v
    onchange?.(v)
  }

  function placer() {
    if (!pop || !bouton) return
    pop.style.maxHeight = ''
    const { left, top, hauteurMax } = placerSous(bouton.getBoundingClientRect(), pop.offsetWidth, pop.offsetHeight, innerWidth, innerHeight)
    pop.style.left = `${left}px`
    pop.style.top = `${top}px`
    pop.style.maxHeight = hauteurMax === null ? '' : `${hauteurMax}px`
  }

  function centrerColonnes() {
    for (const choisi of pop?.querySelectorAll<HTMLElement>('.cdate-opt.choisi') ?? []) {
      const col = choisi.parentElement!
      col.scrollTop = choisi.offsetTop - (col.clientHeight - choisi.offsetHeight) / 2
      col.scrollLeft = choisi.offsetLeft - (col.clientWidth - choisi.offsetWidth) / 2
    }
  }

  async function surOuverture() {
    aujourdhui = isoDe(new Date())
    const depart = jour || aujourdhui
    curseur = dansBornes(depart, min, max) ? depart : (min?.slice(0, 10) && depart < min ? min.slice(0, 10) : (max?.slice(0, 10) ?? depart))
    ouvert = true
    await tick()
    placer()
    centrerColonnes()
    const cible = pop?.querySelector<HTMLElement>(avecJour ? '.cdate-jour[tabindex="0"]' : '.cdate-opt.choisi, .cdate-opt')
    cible?.focus({ preventScroll: true })
  }

  function fermer(rendreFocus = false) {
    if (natif && pop?.matches(':popover-open')) pop.hidePopover()
    ouvert = false
    if (rendreFocus) bouton?.focus()
  }

  function basculer(e: ToggleEvent) {
    if (e.newState === 'open') void surOuverture()
    else ouvert = false
  }

  function clicChamp() {
    if (natif) return
    if (ouvert) fermer()
    else void surOuverture()
  }

  function choisirJour(iso: string) {
    if (!dansBornes(iso, min, max)) return
    curseur = iso
    ecrire(composer(type, iso, heure || heureParDefaut()))
    if (type === 'date') fermer(true)
  }

  function choisirHeure(h: number) {
    ecrire(composer(type, jour || curseur, heureIso(h, heureLue?.min ?? 0)))
  }

  function choisirMinute(m: number) {
    ecrire(composer(type, jour || curseur, heureIso(heureLue?.h ?? new Date().getHours(), m)))
  }

  function maintenant() {
    curseur = aujourdhui
    ecrire(composer(type, aujourdhui, heureParDefaut()))
    fermer(true)
  }

  function effacer() {
    ecrire('')
    fermer(true)
  }

  async function allerA(iso: string) {
    curseur = iso
    await tick()
    pop?.querySelector<HTMLElement>(`.cdate-jour[data-iso="${iso}"]`)?.focus()
  }

  function toucheGrille(e: KeyboardEvent) {
    let cible = ''
    if (e.key in DEPLACEMENTS) cible = decalerJour(curseur, DEPLACEMENTS[e.key])
    else if (e.key === 'Home') cible = debutSemaine(curseur)
    else if (e.key === 'End') cible = decalerJour(debutSemaine(curseur), 6)
    else if (e.key === 'PageUp' || e.key === 'PageDown') cible = decalerMois(curseur, (e.key === 'PageUp' ? -1 : 1) * (e.shiftKey ? 12 : 1))
    if (!cible) return
    e.preventDefault()
    void allerA(cible)
  }

  function touche(e: KeyboardEvent) {
    if (e.key !== 'Escape') return
    e.preventDefault()
    e.stopPropagation()
    fermer(true)
  }

  $effect(() => {
    const el = pop
    if (!el) return
    const sansLabel = (e: MouseEvent) => e.preventDefault()
    el.addEventListener('keydown', touche)
    el.addEventListener('click', sansLabel)
    return () => {
      el.removeEventListener('keydown', touche)
      el.removeEventListener('click', sansLabel)
    }
  })

  $effect(() => {
    if (!ouvert) return
    const auDefilement = (e: Event) => { if (!pop?.contains(e.target as Node)) fermer() }
    const auRedimensionnement = () => fermer()
    window.addEventListener('scroll', auDefilement, true)
    window.addEventListener('resize', auRedimensionnement)
    return () => {
      window.removeEventListener('scroll', auDefilement, true)
      window.removeEventListener('resize', auRedimensionnement)
    }
  })
</script>

<span class="cdate {classe}">
  <button bind:this={bouton} type="button" class="plbls-input cdate-champ" {id} {disabled} aria-haspopup="dialog" aria-expanded={ouvert} aria-controls="{uid}-pop" aria-label={label ? (texte ? `${label} : ${texte}` : label) : undefined} aria-describedby={label ? undefined : `${uid}-val`} popovertarget={natif ? `${uid}-pop` : undefined} onclick={clicChamp}>
    <span id="{uid}-val" class="cdate-texte" class:vide={!texte}>{texte || placeholder || (type === 'time' ? '--:--' : 'Choisir…')}</span>
    <Icon name={type === 'time' ? 'horloge' : 'calendar'} size={16} />
  </button>
  {#if required}<input class="cdate-requis" tabindex="-1" aria-hidden="true" required value={value} onfocus={() => bouton?.focus()} />{/if}
  <div bind:this={pop} id="{uid}-pop" class="cdate-pop" class:sans-jour={!avecJour} class:ouvert popover={natif ? 'auto' : undefined} role="dialog" tabindex="-1" aria-label={label ? `${label} : ${titre.toLowerCase()}` : titre} ontoggle={basculer}>
    {#if ouvert}
      <div class="cdate-corps">
        {#if avecJour}
          <div class="cdate-cal">
            <div class="cdate-tete">
              <strong class="cdate-mois" aria-live="polite">{MOIS[vue.m]} {vue.a}</strong>
              <button type="button" class="v-ib sm" aria-label="Mois précédent" onclick={() => (curseur = decalerMois(curseur, -1))}><Icon name="gauche" size={16} /></button>
              <button type="button" class="v-ib sm" aria-label="Mois suivant" onclick={() => (curseur = decalerMois(curseur, 1))}><Icon name="droite" size={16} /></button>
            </div>
            <div class="cdate-semaine" aria-hidden="true">{#each JOURS_COURTS as j (j)}<span>{j}</span>{/each}</div>
            <div class="cdate-jours" role="group" aria-label="{MOIS[vue.m]} {vue.a}">
              {#each grille as d (d.iso)}
                <button type="button" class="cdate-jour" class:hors={d.horsMois} class:auj={d.iso === aujourdhui} class:choisi={d.iso === jour} data-iso={d.iso} tabindex={d.iso === curseur ? 0 : -1} disabled={!dansBornes(d.iso, min, max)} aria-pressed={d.iso === jour} aria-current={d.iso === aujourdhui ? 'date' : undefined} aria-label={libelleJourLong(d.iso)} onkeydown={toucheGrille} onclick={() => choisirJour(d.iso)}>{d.jour}</button>
              {/each}
            </div>
          </div>
        {/if}
        {#if avecHeure}
          <div class="cdate-heure">
            <div class="cdate-colonne"><span class="cdate-col-titre" aria-hidden="true">h</span><div class="cdate-col" role="group" aria-label="Heures">
              {#each HEURES as h (h)}<button type="button" class="cdate-opt" class:choisi={heureLue?.h === h} aria-pressed={heureLue?.h === h} aria-label="{h} h" onclick={() => choisirHeure(h)}>{deux(h)}</button>{/each}
            </div></div>
            <div class="cdate-colonne"><span class="cdate-col-titre" aria-hidden="true">min</span><div class="cdate-col" role="group" aria-label="Minutes">
              {#each minutes as m (m)}<button type="button" class="cdate-opt" class:choisi={heureLue?.min === m} aria-pressed={heureLue?.min === m} aria-label="{m} min" onclick={() => choisirMinute(m)}>{deux(m)}</button>{/each}
            </div></div>
          </div>
        {/if}
      </div>
      <div class="cdate-pied">
        {#if !required && value}<button type="button" class="v-btn ghost sm" onclick={effacer}>Effacer</button>{/if}
        <span class="grow"></span>
        <button type="button" class="v-btn sec sm" disabled={avecJour && !dansBornes(aujourdhui, min, max)} onclick={maintenant}>{type === 'date' ? 'Aujourd’hui' : 'Maintenant'}</button>
        {#if avecHeure}<button type="button" class="v-btn sm" onclick={() => fermer(true)}>OK</button>{/if}
      </div>
    {/if}
  </div>
</span>

<style>
  .cdate { position: relative; display: inline-flex; min-width: 0; }
  .cdate-champ { display: inline-flex; align-items: center; gap: 10px; width: 100%; min-width: 0; text-align: left; font-variant-numeric: tabular-nums; cursor: pointer; }
  .cdate-champ :global(.icon) { flex: none; margin-left: auto; color: var(--gris); transition: color var(--d) var(--sortie); }
  .cdate-champ:hover:not(:disabled) { border-color: var(--encre-2); }
  .cdate-champ:hover:not(:disabled) :global(.icon), .cdate-champ[aria-expanded='true'] :global(.icon) { color: var(--encre); }
  .cdate-champ[aria-expanded='true'] { border-color: var(--encre); box-shadow: var(--halo); }
  .cdate-champ:disabled { opacity: 0.5; cursor: not-allowed; }
  .cdate-texte { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .cdate-texte.vide { color: var(--gris-2); }
  .cdate-requis { position: absolute; left: 24px; bottom: 0; width: 1px; height: 1px; padding: 0; border: 0; opacity: 0; pointer-events: none; }

  .cdate-pop { position: fixed; inset: auto; margin: 0; padding: 14px; border: 0; border-radius: var(--r-l); background: var(--surface); color: var(--encre); box-shadow: var(--o2); overflow-y: auto; overscroll-behavior: contain; }
  .cdate-pop:not([popover], .ouvert) { display: none; }
  .cdate-pop:popover-open { animation: v-monte var(--d) var(--sortie); }
  .cdate-corps { display: flex; gap: 14px; }
  .cdate-tete { display: flex; align-items: center; gap: 2px; margin-bottom: 6px; padding-left: 6px; }
  .cdate-mois { flex: 1; font-family: var(--f-titre); font-size: 16px; font-weight: 700; letter-spacing: -0.02em; }
  .cdate-mois::first-letter { text-transform: uppercase; }
  .cdate-semaine, .cdate-jours { display: grid; grid-template-columns: repeat(7, 36px); gap: 2px; }
  .cdate-semaine span { display: grid; place-items: center; height: 28px; color: var(--gris); font-family: var(--f-mono); font-size: var(--t-min); letter-spacing: 0.06em; text-transform: uppercase; }
  .cdate-jour { width: 36px; height: 36px; padding: 0; border: 0; border-radius: var(--r-p); background: transparent; color: var(--encre); font: inherit; font-size: 14px; font-variant-numeric: tabular-nums; cursor: pointer; transition: background var(--d) var(--sortie), color var(--d) var(--sortie); }
  .cdate-jour:hover:not(:disabled, .choisi) { background: var(--rose-doux); }
  .cdate-jour.hors { color: var(--gris-2); }
  .cdate-jour.auj { font-weight: 700; box-shadow: inset 0 0 0 1.5px var(--rose-fonce); }
  .cdate-jour.choisi { background: var(--encre); color: var(--papier); font-weight: 700; box-shadow: none; }
  .cdate-jour:focus-visible { outline: none; box-shadow: var(--anneau); }
  .cdate-jour:disabled { opacity: 0.35; cursor: not-allowed; }

  .cdate-heure { display: flex; gap: 4px; padding-left: 14px; border-left: 1px solid var(--trait); }
  .cdate-colonne { display: flex; flex-direction: column; gap: 4px; }
  .cdate-col-titre { color: var(--gris); font-family: var(--f-mono); font-size: var(--t-min); letter-spacing: 0.06em; line-height: 28px; text-align: center; text-transform: uppercase; }
  .cdate-col { position: relative; display: flex; flex-direction: column; gap: 2px; width: 52px; max-height: 252px; padding: 2px; overflow-y: auto; scrollbar-width: thin; }
  .sans-jour .cdate-corps { justify-content: center; }
  .sans-jour .cdate-heure { padding-left: 0; border-left: 0; }
  .sans-jour .cdate-col { max-height: 224px; }
  .cdate-opt { flex: none; height: 32px; padding: 0; border: 0; border-radius: var(--r-s); background: transparent; color: var(--encre-2); font: inherit; font-size: 14px; font-variant-numeric: tabular-nums; cursor: pointer; transition: background var(--d) var(--sortie), color var(--d) var(--sortie); }
  .cdate-opt:hover:not(.choisi) { background: var(--rose-doux); color: var(--encre); }
  .cdate-opt.choisi { background: var(--encre); color: var(--papier); font-weight: 700; }
  .cdate-opt:focus-visible { outline: none; box-shadow: var(--anneau-in); }

  .cdate-pied { display: flex; align-items: center; gap: 8px; margin-top: 12px; padding-top: 12px; border-top: 1px solid var(--trait); }

  @media (max-width: 480px) {
    .cdate-corps { flex-direction: column; }
    .cdate-pop:not(.sans-jour) .cdate-heure { flex-direction: column; gap: 6px; padding: 12px 0 0; border-left: 0; border-top: 1px solid var(--trait); }
    .cdate-pop:not(.sans-jour) .cdate-colonne { flex-direction: row; align-items: center; }
    .cdate-pop:not(.sans-jour) .cdate-col-titre { flex: none; width: 32px; text-align: left; }
    .cdate-pop:not(.sans-jour) .cdate-col { flex-direction: row; width: auto; max-width: 232px; max-height: none; overflow-x: auto; overflow-y: hidden; }
    .cdate-pop:not(.sans-jour) .cdate-opt { width: 40px; }
  }
</style>
