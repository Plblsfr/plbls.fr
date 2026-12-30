<script lang="ts">
  import { tick, type Snippet } from 'svelte'
  import { Alerte, BoutonFichier, BoutonIcone, Icon } from '@plbls/ui-svelte'
  import BoutonDictee from '../estompe/components/BoutonDictee.svelte'
  import { Dictee } from '../estompe/lib/dictee.svelte'
  import { ZoneDictee } from '../estompe/lib/dictee-zone'
  import type { Mode } from './ia'
  import { lirePiece } from './fichiers'
  import { ia, texteErreur } from './ia.svelte'
  import { auClavier, placerCurseur } from './interface.svelte'

  let { cle, mode, placeholder, label = 'Message', envoi = 'Envoyer', joindre = true, lignes = 1, curseur = false, occupe = false, suivi = false, desactive = false, onenvoyer, onarreter, avant, outils }: {
    cle: string
    mode: Mode
    placeholder: string
    label?: string
    envoi?: string
    joindre?: boolean
    lignes?: number
    curseur?: boolean
    occupe?: boolean
    suivi?: boolean
    desactive?: boolean
    onenvoyer: () => unknown
    onarreter?: () => unknown
    avant?: Snippet
    outils?: Snippet
  } = $props()

  let champ = $state<HTMLTextAreaElement>()
  let lecture = $state(false)
  let refus = $state('')
  const saisie = $derived(ia.saisie(cle))
  const vide = $derived(!saisie.texte.trim() && !saisie.pieces.length)

  const dictee = new Dictee(true)
  $effect(() => {
    void cle
    return () => dictee.abandonner()
  })
  function dicter() {
    const ici = cle
    const zone = new ZoneDictee(saisie.texte, champ!.selectionStart, champ!.selectionEnd)
    return (dicte: string) => {
      const r = zone.ecrire(ia.saisie(ici).texte, dicte)
      if (!r) return false
      ia.ecrire(ici, { texte: r.texte })
      void tick().then(() => { champ?.setSelectionRange(r.curseur, r.curseur); if (champ) champ.scrollTop = champ.scrollHeight })
      return true
    }
  }

  export const placer = () => void tick().then(() => placerCurseur(champ, curseur))
  $effect(() => {
    void cle
    refus = ''
    placer()
  })

  export async function ajouter(fichiers: File[]) {
    if (!joindre || !fichiers.length) return
    const ici = cle
    refus = ''
    lecture = true
    try {
      for (const f of fichiers) {
        const p = await lirePiece(f)
        if (mode !== 'discuter' && p.genre !== 'image') throw new Error(`« ${f.name} » n’est pas une image`)
        const deja = ia.saisie(ici)
        ia.ecrire(ici, { pieces: [...deja.pieces, p].slice(mode === 'image' ? -4 : mode === 'video' ? -1 : 0) })
      }
    } catch (e) {
      refus = texteErreur(e)
    } finally {
      lecture = false
      placer()
    }
  }

  async function envoyer() {
    await dictee.arreter()
    if (!vide && !lecture && !desactive && (!occupe || suivi)) void onenvoyer()
  }

  function clavier(e: KeyboardEvent) {
    if (e.key !== 'Enter' || e.shiftKey || e.isComposing) return
    e.preventDefault()
    void envoyer()
  }

  const dansLaPage = (e: DragEvent) => joindre && e.target instanceof Element && !!e.target.closest('.ia-espace') && !!e.dataTransfer?.types.includes('Files')
  const deposer = (e: DragEvent) => {
    if (!dansLaPage(e)) return
    e.preventDefault()
    void ajouter([...(e.dataTransfer?.files ?? [])])
  }
  const coller = (e: ClipboardEvent) => {
    const f = [...(e.clipboardData?.files ?? [])]
    if (!f.length || !joindre) return
    e.preventDefault()
    void ajouter(f)
  }
</script>

<svelte:window ondragover={(e) => { if (dansLaPage(e)) e.preventDefault() }} ondrop={deposer} />

<form class="ia-saisie" onsubmit={(e) => { e.preventDefault(); void envoyer() }}>
  {#if refus}<Alerte ton="danger">{refus}</Alerte>{/if}
  {@render avant?.()}
  <div class="ia-boite">
    {#if saisie.pieces.length}
      <ul class="ia-pieces">
        {#each saisie.pieces as p, i (i)}
          <li class="v-chip">{#if p.genre === 'image'}<img src={p.contenu} alt="" />{:else}<Icon name="file" size={14} />{/if}<span class="v-ell">{p.nom}</span><BoutonIcone icone="x" taille="sm" label="Retirer {p.nom}" onclick={() => { ia.ecrire(cle, { pieces: saisie.pieces.filter((_, j) => j !== i) }); placer() }} /></li>
        {/each}
      </ul>
    {/if}
    <textarea rows={lignes} placeholder={dictee.phase === 'ecoute' ? 'Je t’écoute…' : auClavier() && lignes === 1 ? `${placeholder} (Maj+Entrée : nouvelle ligne)` : placeholder} aria-label={label} value={saisie.texte} oninput={(e) => ia.ecrire(cle, { texte: e.currentTarget.value })} bind:this={champ} onkeydown={clavier} onpaste={coller}></textarea>
    <div class="ia-saisie-ligne">
      {#if joindre}<BoutonFichier class="ia-joindre" label="Joindre des fichiers" multiple={mode !== 'video'} accept={mode === 'discuter' ? undefined : 'image/*'} onfichiers={(f) => void ajouter(f)} />{/if}
      {@render outils?.()}
      <span class="ia-fin">
        <BoutonDictee {dictee} commencer={dicter} class="ia-dicter" />
        {#if occupe}<BoutonIcone icone="stop" label="Arrêter" class="ia-envoi" onclick={() => void onarreter?.()} />{/if}
        {#if !occupe || suivi}<BoutonIcone type="submit" icone="envoi" label={envoi} class="ia-envoi" disabled={vide || lecture || desactive} />{/if}
      </span>
    </div>
  </div>
</form>
