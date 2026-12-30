<script lang="ts">
  import { tick } from 'svelte'
  import { Bouton, Icon, confirmer } from '@plbls/ui-svelte'
  import { direErreur, pinValide } from './ia'
  import { ia, texteErreur } from './ia.svelte'

  const creation = $derived(!ia.etat?.configure)
  let pin = $state('')
  let premier = $state<string | null>(null)
  let erreur = $state('')
  let secoue = $state(false)
  let occupe = $state(false)
  let touche = $state('')
  let champ: HTMLInputElement
  let echo: ReturnType<typeof setTimeout>

  const pret = $derived(pinValide(pin))
  const confirmation = $derived(creation && premier !== null)
  const aide = $derived(erreur || (pret ? `${pin.length} / 12 · Entrée pour valider` : `${pin.length} / 6 minimum`))

  function echouer(message: string) {
    erreur = message
    pin = ''
    secoue = true
  }

  function saisir(e: Event & { currentTarget: HTMLInputElement }) {
    const brut = e.currentTarget.value.replace(/\D/g, '').slice(0, 12)
    e.currentTarget.value = brut
    if (brut.length > pin.length) allumer(brut.at(-1)!)
    pin = brut
    erreur = ''
  }

  function allumer(c: string) {
    touche = c
    clearTimeout(echo)
    echo = setTimeout(() => (touche = ''), 140)
  }

  function taper(c: string) {
    if (occupe || pin.length >= 12) return
    pin += c
    erreur = ''
    allumer(c)
    champ.focus()
  }

  function effacer() {
    pin = pin.slice(0, -1)
    erreur = ''
    champ.focus()
  }

  const garderFocus = (e: PointerEvent) => e.preventDefault()

  async function valider(e: SubmitEvent) {
    e.preventDefault()
    if (occupe) return
    if (!pret) return void (erreur = `Encore ${6 - pin.length} chiffre${6 - pin.length > 1 ? 's' : ''}.`)
    if (creation && premier === null) {
      premier = pin
      pin = ''
      erreur = ''
      return champ.focus()
    }
    if (creation && pin !== premier) {
      premier = null
      return echouer('Les deux codes ne correspondent pas. Choisis-le à nouveau.')
    }
    occupe = true
    try {
      await ia.ouvrir(pin, creation)
    } catch (err) {
      echouer(direErreur(texteErreur(err))?.texte ?? '')
    } finally {
      occupe = false
      await tick()
      champ?.focus()
    }
  }

  function recommencer() {
    premier = null
    pin = ''
    erreur = ''
    champ.focus()
  }

  async function oublie() {
    const ok = await confirmer({
      titre: 'Tout effacer et recommencer',
      message: 'Sans le code PIN, les discussions et les images de l’espace IA sont illisibles. Les effacer définitivement pour choisir un nouveau code ? Les modèles téléchargés sont gardés.',
      action: 'Tout effacer',
      destructif: true,
    })
    if (!ok) return
    try {
      await ia.effacer()
      pin = ''
      erreur = ''
    } catch (err) {
      erreur = direErreur(texteErreur(err))?.texte ?? ''
    }
  }
</script>

<div class="acces">
  <form class="acces-carte pin" onsubmit={valider}>
    <div class="pin-tete">
      <span class="acces-pastille" aria-hidden="true"><Icon name="cadenas" size={22} /></span>
      <span class="pin-etape">{creation ? (confirmation ? '2 / 2 · confirmer' : '1 / 2 · choisir') : 'chiffré sur cet appareil'}</span>
    </div>
    <div class="pin-titre">
      <h1>{creation ? (confirmation ? 'Encore une fois' : 'Choisis ton code') : 'IA locale'}</h1>
      <p class="acces-texte">
        {#if !creation}
          Saisis ton code PIN pour ouvrir l’espace IA.
        {:else if confirmation}
          Retape le même code pour le confirmer.
        {:else}
          Une IA qui tourne sur ton appareil. Rien n’est envoyé au serveur de Plbls. Discussions, fichiers et images sont chiffrés avec ce code, sur cet appareil. <strong>Sans lui, ils sont perdus.</strong>
        {/if}
      </p>
    </div>

    <div class="pin-rangee" class:secoue class:faux={!!erreur} onanimationend={() => (secoue = false)}>
      <!-- svelte-ignore a11y_autofocus -->
      <input
        bind:this={champ}
        id="ia-pin"
        class="pin-champ"
        type="password"
        inputmode="none"
        autocomplete="off"
        maxlength="12"
        value={pin}
        oninput={saisir}
        disabled={occupe}
        autofocus
        aria-label={confirmation ? 'Confirmer le code PIN' : 'Code PIN, 6 à 12 chiffres'}
        aria-describedby="ia-pin-aide"
        aria-invalid={!!erreur}
      />
      {#each { length: 12 } as _, i (i)}
        <span class="pin-point" class:option={i >= 6} class:plein={i < pin.length} class:courant={i === pin.length} aria-hidden="true"></span>
      {/each}
    </div>
    <p id="ia-pin-aide" class="pin-aide" class:faux={!!erreur} aria-live="polite">{aide}</p>

    <div class="pin-pave">
      {#each ['1', '2', '3', '4', '5', '6', '7', '8', '9'] as c (c)}
        <button type="button" class="pin-touche" class:allumee={touche === c} disabled={occupe} onpointerdown={garderFocus} onclick={() => taper(c)}>{c}</button>
      {/each}
      <button type="button" class="pin-touche discrete" disabled={occupe || !pin} onpointerdown={garderFocus} onclick={effacer} aria-label="Effacer le dernier chiffre"><Icon name="gauche" size={20} /></button>
      <button type="button" class="pin-touche" class:allumee={touche === '0'} disabled={occupe} onpointerdown={garderFocus} onclick={() => taper('0')}>0</button>
      <button type="submit" class="pin-touche valider" class:pret disabled={occupe} aria-busy={occupe} onpointerdown={garderFocus}
        aria-label={creation ? (confirmation ? 'Créer l’espace IA' : 'Suivant') : 'Déverrouiller'}>
        <Icon name={occupe ? 'sablier' : 'droite'} size={20} />
      </button>
    </div>

    {#if confirmation}
      <Bouton variante="lien" onclick={recommencer}>Choisir un autre code</Bouton>
    {:else if !creation}
      <Bouton variante="lien" onclick={oublie}>Code oublié ?</Bouton>
    {/if}
  </form>
</div>

<style>
  .pin { gap: 20px; }
  .pin-tete { display: flex; align-items: center; justify-content: space-between; }
  .pin-etape, .pin-aide { font-family: var(--f-mono); font-size: 14px; color: var(--gris); }
  .pin-titre { display: flex; flex-direction: column; gap: 6px; }
  .pin-titre h1 { margin: 0; font-family: var(--f-titre); font-size: 28px; font-weight: 700; line-height: 1.1; letter-spacing: -0.03em; }
  .pin-titre p { margin: 0; }

  .pin-rangee { position: relative; display: flex; align-items: center; justify-content: center; gap: 8px; height: 44px; border-radius: var(--r-p); transition: box-shadow var(--d) var(--sortie); }
  .pin-rangee:has(:focus-visible) { box-shadow: var(--halo); }
  .pin-champ { position: absolute; inset: 0; width: 100%; height: 100%; opacity: 0; border: 0; padding: 0; font-size: 16px; caret-color: transparent; cursor: text; }
  .pin-point { flex: none; width: 14px; height: 14px; border-radius: var(--r-p); box-sizing: border-box; border: 2px solid var(--trait-fort); transition: background var(--d) var(--sortie), border-color var(--d) var(--sortie), transform var(--d-l) var(--ressort); }
  .pin-point.option { width: 8px; height: 8px; border-width: 1.5px; border-style: dashed; }
  .pin-point.plein { background: var(--encre); border: 0; transform: scale(1.15); }
  .pin-rangee:focus-within .pin-point.courant { border: 2px solid var(--rose-fonce); box-shadow: 0 0 0 3px color-mix(in srgb, var(--rose-fonce) 22%, transparent); }
  .pin-rangee.faux .pin-point { border-color: var(--danger); }
  .pin-aide { margin: -8px 0 0; text-align: center; min-height: 1.5em; }
  .pin-aide.faux { color: var(--danger); }

  .pin-pave { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 10px; }
  .pin-touche { display: inline-flex; align-items: center; justify-content: center; height: 56px; border: 0; border-radius: var(--r); background: var(--papier-2); color: var(--encre); font: 600 22px var(--f-texte); font-variant-numeric: tabular-nums; cursor: pointer; touch-action: manipulation; transition: background var(--d) var(--sortie), transform var(--d) var(--sortie), color var(--d) var(--sortie); }
  .pin-touche:hover:not(:disabled) { background: var(--papier-3); }
  .pin-touche:active:not(:disabled), .pin-touche.allumee { background: var(--papier-3); transform: scale(0.94); }
  .pin-touche:focus-visible { outline: none; box-shadow: var(--anneau); }
  .pin-touche:disabled { cursor: not-allowed; opacity: 0.5; }
  .pin-touche.discrete { background: transparent; color: var(--gris); }
  .pin-touche.discrete:hover:not(:disabled) { color: var(--encre); }
  .pin-touche.valider { color: var(--gris-2); }
  .pin-touche.valider.pret { background: var(--encre); color: var(--papier); }
  .pin-touche.valider.pret:hover:not(:disabled) { background: var(--encre-2); }
  .pin-touche.valider:disabled { opacity: 1; }

  @keyframes secoue { 0%, 100% { transform: none } 20%, 60% { transform: translateX(-8px) } 40%, 80% { transform: translateX(8px) } }
  @media (prefers-reduced-motion: no-preference) {
    .pin-rangee.secoue { animation: secoue 360ms var(--sortie); }
  }
</style>
