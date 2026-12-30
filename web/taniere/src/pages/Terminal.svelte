<script lang="ts">
  import '@xterm/xterm/css/xterm.css'
  import { Alerte, Bouton } from '@plbls/ui-svelte'
  import { onDestroy, tick } from 'svelte'
  import { messageOf } from '$socle/lib/ui'
  import { requestAt } from '../lib/api'
  import { avecPreuve } from '../lib/preuve.svelte'

  const TOUCHES = [['Échap', '\x1b'], ['Tab', '\t'], ['Ctrl C', '\x03'], ['Ctrl D', '\x04'], ['↑', '\x1b[A'], ['↓', '\x1b[B']]
  const COUPEE = 'La connexion est coupée.'

  let cadre = $state<HTMLElement>()
  let etat = $state<'ferme' | 'ouverture' | 'ouvert' | 'fini'>('ferme')
  let message = $state('')
  let manquants = $state.raw<string[]>([])
  let taper = $state.raw<(t: string) => void>(() => {})
  let fermer = () => {}
  let detruit = false

  async function ouvrir() {
    fermer()
    etat = 'ouverture'
    message = ''
    try {
      const [{ missing }, { Terminal }, { FitAddon }] = await Promise.all([
        avecPreuve(() => requestAt<{ missing: string[] | null }>('', 'GET', '/api/terminal')), import('@xterm/xterm'), import('@xterm/addon-fit'),
      ])
      manquants = missing ?? []
      if (manquants.length || detruit) { etat = 'ferme'; return }
      etat = 'ouvert'
      await tick()
      const term = new Terminal({ fontFamily: getComputedStyle(cadre!).fontFamily, fontSize: 14, cursorBlink: true, theme: { background: '#16130f', foreground: '#f7f3ee', cursor: '#f6c6d6' } })
      const ajuste = new FitAddon()
      const ws = new WebSocket(`${location.origin.replace(/^http/, 'ws')}/api/terminal/session`)
      ws.binaryType = 'arraybuffer'
      const envoyer = (d: string | Uint8Array<ArrayBuffer>) => { if (ws.readyState === WebSocket.OPEN) ws.send(d) }
      taper = (t) => envoyer(new TextEncoder().encode(t))
      const mesurer = () => envoyer(JSON.stringify({ cols: term.cols, rows: term.rows }))
      term.loadAddon(ajuste)
      term.open(cadre!)
      term.attachCustomKeyEventHandler((e) => !(e.ctrlKey && !e.shiftKey && !e.altKey && (e.key === 'v' || (e.key === 'c' && term.hasSelection()))))
      term.onData(taper)
      term.onBinary((b) => envoyer(Uint8Array.from(b, (c) => c.charCodeAt(0))))
      term.onResize(mesurer)
      const taille = new ResizeObserver(() => ajuste.fit())
      taille.observe(cadre!)
      const finir = (raison: string) => { if (etat === 'ouvert') { etat = 'fini'; message = raison; term.options.disableStdin = true } }
      ws.onopen = () => { ajuste.fit(); mesurer(); term.focus() }
      ws.onmessage = ({ data }) => { if (typeof data === 'string') finir((JSON.parse(data) as { end: string }).end); else term.write(new Uint8Array(data as ArrayBuffer)) }
      ws.onclose = () => finir(COUPEE)
      fermer = () => { ws.onclose = null; ws.onmessage = null; ws.close(); taille.disconnect(); term.dispose() }
    } catch (e) { etat = 'ferme'; message = messageOf(e, 'Le terminal n’a pas pu s’ouvrir.') }
  }
  onDestroy(() => { detruit = true; fermer() })
</script>

<div class="ad-page">
  {#if manquants.length}<Alerte ton="attention" titre="Le terminal n’est pas réglé">À ajouter dans les variables de Tanière : {manquants.join(', ')}.</Alerte>{/if}
  {#if message}<Alerte ton={etat === 'fini' ? 'attention' : 'danger'}>{message}</Alerte>{/if}
  {#if etat !== 'ouvert'}
    <div class="ad-rang">
      <p class="ad-grow ad-doux">Changer de page ou verrouiller Tanière ferme le terminal et arrête ce qui y tourne. Pour une commande longue, lance d’abord <code>tmux</code>.</p>
      <Bouton icone="codeligne" occupe={etat === 'ouverture'} onclick={ouvrir}>{etat === 'fini' ? 'Rouvrir le terminal' : 'Ouvrir le terminal'}</Bouton>
    </div>
  {/if}
  {#if etat === 'ouvert' || etat === 'fini'}
    <div class="boite"><div class="cadre" bind:this={cadre}></div></div>
    {#if etat === 'ouvert'}
      <div class="touches" role="group" aria-label="Touches du terminal">{#each TOUCHES as [nom, code] (nom)}<Bouton variante="contour" compact onpointerdown={(e: PointerEvent) => e.preventDefault()} onclick={() => taper(code)}>{nom}</Bouton>{/each}</div>
    {/if}
  {/if}
</div>

<style>
  .boite { padding: 12px; border-radius: var(--r-l); background: #16130f; }
  .cadre { height: max(260px, calc(100dvh - 240px)); font-family: var(--f-mono); }
  .touches { display: none; flex-wrap: wrap; gap: 8px; }
  code { font-family: var(--f-mono); }
  @media (pointer: coarse) { .touches { display: flex; } }
</style>
