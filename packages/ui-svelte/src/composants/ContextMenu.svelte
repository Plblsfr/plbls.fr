<script lang="ts">
  import Icon from './Icon.svelte'
  import { ctxmenu, flipY, placeMenu, type MenuItem } from '../lib/ctxmenu.svelte'
  import { fermableParRetour } from '../lib/retour'

  const kbdOf = (it: MenuItem) => (it as MenuItem & { kbd?: string }).kbd ?? ''

  let el = $state<HTMLElement>()
  let pos = $state({ left: 0, top: 0 })
  let opener: Element | null = null
  let largeur = 0
  let gardeSaisie = $state(false)
  let nouvelAppui = false
  let valeurs = $state<Record<string, number>>({})
  const PANNEAU = 900
  const enBas = $derived(!!ctxmenu.at?.tactile && window.innerWidth <= PANNEAU)
  const SAISIE = 'input, textarea, [contenteditable="true"]'
  const FOCUSABLES = 'button:not(:disabled), input'
  const close = (rendreFocus = false) => {
    if (rendreFocus === true && opener?.isConnected) (opener as HTMLElement).focus?.()
    ctxmenu.at = null
  }
  $effect(() => { if (ctxmenu.at) return fermableParRetour(() => close(true)) })
  const lancer = (run: () => void) => {
    close(true)
    run()
  }

  $effect(() => {
    const at = ctxmenu.at
    if (!at || !el) return
    opener = at.opener ?? document.activeElement
    valeurs = {}
    nouvelAppui = false
    largeur = window.innerWidth
    pos = placeMenu(at.x, at.up ? at.y - el.offsetHeight : flipY(at.y, el.offsetHeight, window.innerHeight, at.haut), el.offsetWidth, el.offsetHeight, window.innerWidth, window.innerHeight)
    gardeSaisie = !!at.tactile && !!document.activeElement?.matches(SAISIE)
    if (!gardeSaisie) el.querySelector<HTMLElement>(FOCUSABLES)?.focus()
  })

  $effect(() => {
    const fin = new AbortController()
    const options = { capture: true, passive: true, signal: fin.signal }
    window.addEventListener('touchstart', () => (nouvelAppui = true), options)
    window.addEventListener('touchmove', (e) => { if (ctxmenu.at && (nouvelAppui || !ctxmenu.at.tactile) && !el?.contains(e.target as Node)) close(true) }, options)
    return () => fin.abort()
  })

  function key(e: KeyboardEvent) {
    if (!ctxmenu.at) return
    if (e.key === 'Escape') {
      e.stopPropagation()
      return void close(true)
    }
    const b = [...el!.querySelectorAll<HTMLElement>(FOCUSABLES)]
    const i = b.indexOf(document.activeElement as HTMLElement)
    const next = e.key === 'ArrowDown' ? (i + 1) % b.length : e.key === 'ArrowUp' ? (i - 1 + b.length) % b.length : -1
    if (next < 0 || !b.length) return
    e.preventDefault()
    b[next].focus()
  }
</script>

<svelte:window onkeydowncapture={key} onpointerdown={(e) => { if (ctxmenu.at && !el?.contains(e.target as Node)) close() }} onblur={() => close()} onresize={() => { if (window.innerWidth !== largeur) close() }} onwheel={() => close()} />

{#if ctxmenu.at}
  {#if enBas}<div class="ctxmenu-voile" aria-hidden="true"></div>{/if}
  <div class="v-menu ctxmenu" class:ctxmenu--bas={enBas} role="menu" bind:this={el} style={enBas ? undefined : `left: ${pos.left}px; top: ${pos.top}px`}>
    {#each ctxmenu.at.items as it (it.label)}
      {#if it.sep}<div class="v-sep" role="separator"></div>{/if}
      {#if it.curseur}
        {@const c = it.curseur}
        <label class="ctxmenu-curseur">
          <span class="ctxmenu-curseur-tete"><span class="ctxmenu-label">{it.label}</span><span class="v-mono">{valeurs[it.label] ?? c.valeur}{c.unite ?? ''}</span></span>
          <input type="range" min={c.min} max={c.max} step={c.pas ?? 1} value={c.valeur} oninput={(e) => { valeurs[it.label] = +e.currentTarget.value; c.onchange(+e.currentTarget.value) }} />
        </label>
      {:else if it.rapides}
        <div class="ctxmenu-rapides" role="group" aria-label={it.label}>
          {#each it.rapides as r (r.label)}<button role="menuitem" class="v-mi" aria-label={r.label} title={r.label} onmousedown={(e) => { if (gardeSaisie) e.preventDefault() }} onclick={() => lancer(r.run)}>{r.texte}</button>{/each}
        </div>
      {:else if it.suite}
        <button role="menuitem" class="v-mi" aria-haspopup="menu" onmousedown={(e) => { if (gardeSaisie) e.preventDefault() }} onclick={() => (ctxmenu.at = { ...ctxmenu.at!, opener: opener ?? undefined, items: it.suite() })}>
          <span class="ctxmenu-label">{it.label}</span><Icon name="droite" size={15} />
        </button>
      {:else}
      <button role={it.checked === undefined ? 'menuitem' : 'menuitemradio'} class="v-mi" class:dgr={it.danger} class:on={it.checked} aria-checked={it.checked} disabled={it.inactif} onmousedown={(e) => { if (gardeSaisie) e.preventDefault() }} onclick={() => lancer(it.run)}>
        {#if it.icone}<Icon name={it.icone} size={18} />{/if}
        <span class="ctxmenu-label">{it.label}{#if it.aide}<span class="ctxmenu-aide">{it.aide}</span>{/if}</span>
        {#if kbdOf(it)}<kbd class="v-kbd">{kbdOf(it)}</kbd>{/if}
        {#if it.checked}<Icon name="ok" size={15} />{/if}
      </button>
      {/if}
    {/each}
  </div>
{/if}
