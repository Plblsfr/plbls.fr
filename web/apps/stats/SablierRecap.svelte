<script lang="ts">
  import { Attente, BoutonIcone, Bouton } from '@plbls/ui-svelte'
  import { onMount, tick } from 'svelte'
  import { messagerie } from '../../socle/messagerie'
  import { ApiError } from '../../socle/http'
  import { ecransDuRecap, figureDe, themeRecap, titreRecap, type Ecran } from './recap'
  import Compteur from './Compteur.svelte'
  import RecapFeu from './RecapFeu.svelte'
  import RecapNoel from './RecapNoel.svelte'
  import type { Recap } from './sablier'
  import SablierMedaille from './SablierMedaille.svelte'
  import { sablier, type EtatSablier } from './sablier.svelte'
  import type { NomSalon } from './stats'
  import { fermableParRetour } from '../../socle/lib/retour'

  let { id, onclose, etat = sablier, absent }: { id: number; onclose: () => void; etat?: EtatSablier; absent?: string } = $props()
  const BALAYAGE = 48
  const doigt = typeof matchMedia === 'function' && matchMedia('(pointer: coarse)').matches
  let recap = $state.raw<Recap | null>(null)
  let erreur = $state('')
  let introuvable = $state(false)
  let i = $state(0)
  let racine = $state<HTMLElement>()
  let depart: { x: number; y: number } | null = null
  let balaye = false

  const nomSalon: NomSalon = (serveur, salon) => messagerie()?.nomDuSalon(serveur, salon) ?? null
  const ecrans = $derived<Ecran[]>(recap ? ecransDuRecap(recap, nomSalon, doigt) : [])
  const ecran = $derived(ecrans[i])
  const theme = $derived(recap ? themeRecap(recap) : null)
  let enFeu = $state(false)
  const figure = $derived(enFeu && ecran ? figureDe(ecran) : null)
  const dernier = $derived(i === ecrans.length - 1)

  async function charger() {
    try { recap = await etat.lireRecap(id); erreur = '' } catch (e) {
      if (e instanceof ApiError && e.status === 404) introuvable = true
      else erreur = 'Les stats ne répondent pas. Rien n’est perdu.'
    }
  }
  onMount(() => {
    const avant = document.activeElement instanceof HTMLElement ? document.activeElement : null
    void charger()
    void tick().then(() => racine?.focus())
    return () => avant?.focus()
  })

  $effect(() => fermableParRetour(() => onclose()))
  const avancer = () => { if (i < ecrans.length - 1) i++ }
  const reculer = () => { if (i > 0) i-- }

  function touche(e: KeyboardEvent) {
    if (e.key === 'Escape') { e.preventDefault(); onclose(); return }
    if (e.key === 'ArrowRight' || e.key === 'PageDown') { e.preventDefault(); avancer(); return }
    if (e.key === 'ArrowLeft' || e.key === 'PageUp') { e.preventDefault(); reculer(); return }
    if (e.key === 'Home') { e.preventDefault(); i = 0; return }
    if (e.key === 'End') { e.preventDefault(); i = Math.max(0, ecrans.length - 1); return }
    if (e.key !== 'Tab' || !racine) return
    const f = [...racine.querySelectorAll<HTMLElement>('button, a[href]')].filter((el) => !el.hasAttribute('disabled'))
    if (!f.length) return
    const rang = f.indexOf(document.activeElement as HTMLElement)
    const cible = e.shiftKey ? (rang <= 0 ? f.length - 1 : rang - 1) : rang === f.length - 1 ? 0 : rang + 1
    e.preventDefault()
    f[cible].focus()
  }

  function appui(e: PointerEvent) { depart = { x: e.clientX, y: e.clientY }; balaye = false }
  function relache(e: PointerEvent) {
    if (!depart) return
    const dx = e.clientX - depart.x
    const dy = e.clientY - depart.y
    depart = null
    if (Math.abs(dx) < BALAYAGE || Math.abs(dx) < Math.abs(dy)) return
    balaye = true
    if (dx < 0) avancer()
    else reculer()
  }
  const zone = (action: () => void) => () => { if (balaye) { balaye = false; return } action() }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="sab-story" data-theme-recap={theme} bind:this={racine} role="dialog" aria-modal="true" aria-label={recap ? titreRecap(recap) : 'Récap'} tabindex="-1" onkeydown={touche} onpointerdown={appui} onpointerup={relache} onpointercancel={() => (depart = null)}>
  {#if recap && theme === 'noel'}<RecapNoel {recap} {ecrans} {i} />{:else if ecran && theme === 'feu'}<RecapFeu {ecrans} {i} bind:actif={enFeu} />{/if}
  <div class="sab-story-seg" role="img" aria-label={ecrans.length ? `Écran ${i + 1} sur ${ecrans.length}` : 'Chargement'}>
    {#each ecrans as e, n (e.cle)}<i class:on={n <= i}></i>{/each}
  </div>
  <div class="sab-story-tete">
    <p>{recap ? titreRecap(recap) : 'Récap'}</p>
    <BoutonIcone icone="x" label="Fermer le récap" tailleIcone={26} onclick={onclose} />
  </div>
  {#if introuvable}
    <div class="sab-story-corps">
      <p class="sab-story-t">Ce récap ne s’ouvre pas</p>
      <p class="sab-story-p" role="alert">Il n’existe pas, ou ce n’est pas le tien.</p>
      <div class="sab-ligne sab-story-actions">
        <Bouton onclick={onclose}>Retour aux récaps</Bouton>
      </div>
    </div>
  {:else if !ecran}
    <div class="sab-story-corps"><Attente titre="Ce récap ne s’ouvre pas" {erreur} reessayer={charger} texte="Lecture du récap…" /></div>
  {:else}
    <button class="sab-story-nav sab-story-nav--g" type="button" aria-label="Écran précédent" aria-disabled={i === 0} onclick={zone(reculer)}></button>
    <button class="sab-story-nav sab-story-nav--d" type="button" aria-label="Écran suivant" aria-disabled={dernier} onclick={zone(avancer)}></button>
    {#key ecran.cle}
      <div class="sab-story-corps" aria-live="polite" data-ecran={ecran.cle}>
        <p class="sab-story-p">{ecran.surtitre}</p>
        {#if figure}<p class="sab-story-xl"><span class="lu">{ecran.grand.map((m) => m.texte).join('')}</span><span aria-hidden="true">{figure.unite}</span></p>{:else}<p class="sab-story-xl">{#each ecran.grand as m, n (n)}{#if m.fort}<span class="sab-hl sab-hl--pose">{m.texte}</span>{:else if theme}<Compteur texte={m.texte} />{:else}{m.texte}{/if}{/each}</p>{/if}
        {#if ecran.titre.length}<p class="sab-story-t">{#each ecran.titre as m, n (n)}{#if m.fort}<span class="sab-hl">{m.texte}</span>{:else}{m.texte}{/if}{/each}</p>{/if}
        {#if ecran.place}<p class="sab-story-place">{ecran.place}</p>{/if}
        {#if ecran.texte}<p class="sab-story-p">{ecran.texte}</p>{/if}
        {#if ecran.trophees.length}
          <ul class="sab-ligne" aria-label="Trophées débloqués" style:list-style="none" style:margin="0" style:padding="0">
            {#each ecran.trophees as t, n (n)}<li class="sab-gagne"><SablierMedaille icone={t.icon} pose /><span>{t.name}</span></li>{/each}
            {#if ecran.reste > 0}<li><span class="sab-etiquette">+ {ecran.reste}</span></li>{/if}
          </ul>
        {/if}
        {#if dernier}
          <div class="sab-ligne sab-story-actions">
            <Bouton onclick={onclose}>Terminer</Bouton>
            {#if ecrans.length > 1}<Bouton variante="contour" onclick={() => (i = 0)}>Revoir</Bouton>{/if}
          </div>
        {/if}
      </div>
    {/key}
  {/if}
</div>


<style>
  .sab-story-place { align-self: center; padding: 6px 14px; border-radius: var(--r-p); background: #ffd27a; color: #2a1540; font-size: 15px; font-weight: 700; line-height: 1.3; text-shadow: none; }
  @media (min-aspect-ratio: 105/100) { .sab-story-place { align-self: flex-start; } }
  .lu { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
</style>
