<script lang="ts">
  import { prefs } from '../../lib/prefs.svelte'
  import { decorEteint, memoriserDecor, saisonDu, surtitreDu } from '../../lib/saison'

  const maintenant = new Date()
  const saison = saisonDu(maintenant)
  let allume = $state(saison !== null && !decorEteint())
  let sombreSysteme = $state(typeof matchMedia === 'function' && matchMedia('(prefers-color-scheme: dark)').matches)

  $effect(() => {
    if (typeof matchMedia !== 'function') return
    const mq = matchMedia('(prefers-color-scheme: dark)')
    const suivre = () => { sombreSysteme = mq.matches }
    mq.addEventListener('change', suivre)
    return () => mq.removeEventListener('change', suivre)
  })

  const noel = $derived(saison === 'noel' && allume)
  const nuit = $derived(noel || prefs.theme === 'dark' || prefs.theme === 'oled' || (prefs.theme === 'auto' && sombreSysteme))
  const ambiance = $derived(noel ? 'noel' : nuit ? 'nuit' : 'jour')
  const surtitre = $derived(surtitreDu(maintenant, noel ? saison : null))

  function basculer() {
    allume = !allume
    memoriserDecor(allume)
  }

  const flocons = Array.from({ length: 48 }, () => ({
    gauche: Math.random() * 100,
    taille: 1.5 + Math.random() * 2.5,
    derive: Math.round(Math.random() * 40 - 20),
    duree: 9 + Math.random() * 10,
    delai: Math.random() * 18,
  }))

  const sapinsLoin: [number, number, number][] = [[40, 120, 30], [170, 135, 24], [300, 128, 26], [380, 140, 20], [820, 118, 30], [900, 105, 34]]
  const sapinsPres: [number, number, number][] = [[-6, 150, 44], [90, 170, 40], [200, 190, 30], [880, 150, 50], [960, 175, 40]]
</script>

<section class="ciel" data-ambiance={ambiance} aria-labelledby="connexion-titre">
  <div class="decor" aria-hidden="true">
    <div class="astre"></div>
    {#if ambiance === 'jour'}
      <div class="nuage n1"></div>
      <div class="nuage n2"></div>
    {:else}
      <div class="etoiles"></div>
      <div class="filante"></div>
    {/if}
    {#if noel}
      <div class="aurore"></div>
      <div class="neige">
        {#each flocons as f, i (i)}
          <i style:left="{f.gauche}%" style:--taille="{f.taille}px" style:--derive="{f.derive}px" style:animation-duration="{f.duree}s" style:animation-delay="-{f.delai}s"></i>
        {/each}
      </div>
      <svg class="scene" viewBox="0 0 1000 300" preserveAspectRatio="xMidYMax slice" focusable="false">
        <defs>
          <symbol id="ciel-sapin" viewBox="0 0 60 110">
            <rect x="26" y="92" width="8" height="18" fill="#2a1c12" />
            <path d="M30 0 46 30H14ZM30 20 52 58H8ZM30 46 60 94H0Z" fill="#1d4434" />
            <path d="M14 30H46M8 58H52M0 94H60" stroke="#e6edf7" stroke-width="3" stroke-dasharray="6 3" />
          </symbol>
          <linearGradient id="ciel-sol" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#eef3fb" /><stop offset="1" stop-color="#c3cfe6" /></linearGradient>
          <radialGradient id="ciel-lueur"><stop offset="0" stop-color="#ffcf6e" stop-opacity=".5" /><stop offset="1" stop-color="#ffcf6e" stop-opacity="0" /></radialGradient>
        </defs>
        <path d="M0 170C180 130 360 150 520 160S860 120 1000 150V300H0Z" fill="#1b2747" />
        {#each sapinsLoin as [x, y, l] (x)}<use href="#ciel-sapin" {x} {y} width={l} height={l * 1.83} />{/each}
        <path d="M0 220C200 200 420 235 620 225S900 200 1000 215V300H0Z" fill="url(#ciel-sol)" />
        <ellipse cx="660" cy="232" rx="130" ry="46" fill="url(#ciel-lueur)" />
        <g class="fumee" fill="#c9d3e6"><circle cx="698" cy="132" r="7" /><circle cx="698" cy="132" r="9" /><circle cx="698" cy="132" r="11" /></g>
        <rect x="690" y="148" width="16" height="40" fill="#5b3a26" />
        <rect x="686" y="144" width="24" height="8" rx="3" fill="#f1f5fb" />
        <rect x="612" y="184" width="116" height="60" fill="#6b4428" />
        <path d="M612 199H728M612 214H728M612 229H728" stroke="#563620" stroke-width="2" />
        <path d="M616 186 670 146 724 186Z" fill="#5b3a26" />
        <path d="M598 192 670 138 742 192" fill="none" stroke="#f1f5fb" stroke-width="9" stroke-linejoin="round" stroke-linecap="round" />
        <rect class="fenetre" x="628" y="200" width="30" height="26" rx="2" fill="#ffc95c" />
        <path d="M643 200V226M628 213H658" stroke="#6b4428" stroke-width="3" />
        <rect x="684" y="206" width="24" height="38" fill="#3a2416" />
        <path class="guirlande" d="M600 192 670 140 740 192" fill="none" stroke-width="4" stroke-linecap="round" stroke-dasharray="0 14" />
        {#each sapinsPres as [x, y, l] (x)}<use href="#ciel-sapin" {x} {y} width={l} height={l * 1.83} />{/each}
      </svg>
    {/if}
  </div>

  <div class="marque">
    <span class="logo">plbls<span>.fr</span>
      {#if noel}
        <svg class="bonnet" viewBox="0 0 40 32" aria-hidden="true" focusable="false">
          <path d="M6 24C8 10 18 2 30 6c4 2 5 8 4 12L26 12C22 16 18 22 18 24Z" fill="#d6283b" />
          <rect x="3" y="22" width="22" height="7" rx="3.5" fill="#f4f6fb" />
          <circle cx="34" cy="20" r="4" fill="#f4f6fb" />
        </svg>
      {/if}
    </span>
  </div>

  <div class="accroche">
    <p class="surtitre">{surtitre}</p>
    <h1 id="connexion-titre">Un coin du web {noel ? 'illuminé' : 'tenu'} entre <span>amis</span>.</h1>
    <p class="atouts">Messages, vocal, films et musique, à quelques-uns.</p>
  </div>

  <p class="pied">Accès accordé par l'administrateur</p>

  {#if saison}
    <button type="button" class="boule" aria-pressed={allume} aria-label="Décor de saison" title={allume ? 'Éteindre le décor' : 'Allumer le décor'} onclick={basculer}>
      <svg viewBox="0 0 40 48" aria-hidden="true" focusable="false">
        <rect x="16" y="2" width="8" height="7" rx="1.5" fill="#c9a24a" />
        <circle cx="20" cy="28" r="17" fill="currentColor" />
        <path d="M5 26c6 4 24 4 30 0M6 33c6 3 22 3 28 0" stroke="#fff" stroke-opacity=".7" stroke-width="2" fill="none" />
        <circle cx="14" cy="21" r="3.5" fill="#fff" fill-opacity=".55" />
      </svg>
    </button>
  {/if}
</section>

<style>
  .ciel { --c-encre: #16130f; --c-gris: #6a635c; --c-accent: #a3304f; --c-points: rgb(22 19 15 / 10%); --c-trait: rgb(22 19 15 / 8%); position: relative; flex: 1 1 560px; min-width: 0; display: flex; flex-direction: column; gap: 32px; padding: 48px 56px; overflow: hidden; isolation: isolate; color: var(--c-encre); background: linear-gradient(180deg, #f6efe4 0%, #f7f3ee 55%, #fbe9ee 100%); border-right: 1px solid var(--c-trait); transition: background var(--d-l) var(--sortie); }
  .ciel[data-ambiance='nuit'], .ciel[data-ambiance='noel'] { --c-encre: #e9edf5; --c-gris: #8e97aa; --c-accent: #f39abb; --c-points: rgb(255 255 255 / 9%); --c-trait: rgb(255 255 255 / 6%); background: linear-gradient(180deg, #0b1124 0%, #111a35 55%, #151d38 100%); }
  .ciel[data-ambiance='noel'] { background: linear-gradient(180deg, #0b1124 0%, #111a35 50%, #18244a 100%); }
  .ciel::before { content: ''; position: absolute; inset: 0; z-index: -2; background-image: radial-gradient(var(--c-points) 1px, transparent 1.4px); background-size: 22px 22px; pointer-events: none; }
  .decor { position: absolute; inset: 0; z-index: -1; pointer-events: none; }
  .astre { position: absolute; top: 14%; left: 68%; width: clamp(64px, 7vw, 96px); aspect-ratio: 1; border-radius: 50%; background: radial-gradient(circle at 50% 50%, #fff3c4 0%, #ffd166 45%, #ffb347 100%); box-shadow: 0 0 0 18px rgb(255 196 92 / 16%), 0 0 0 42px rgb(255 196 92 / 9%), 0 0 120px 40px rgb(255 180 80 / 35%); animation: flotte 9s ease-in-out infinite alternate; }
  .ciel:not([data-ambiance='jour']) .astre { background: radial-gradient(circle at 38% 36%, #fff 0%, #e6ecf6 62%, #c9d3e6 100%); box-shadow: 0 0 60px 18px rgb(190 210 255 / 22%); }
  .ciel:not([data-ambiance='jour']) .astre::before, .ciel:not([data-ambiance='jour']) .astre::after { content: ''; position: absolute; border-radius: 50%; background: rgb(160 175 205 / 45%); }
  .astre::before { top: 30%; left: 28%; width: 16%; height: 16%; }
  .astre::after { top: 52%; left: 56%; width: 22%; height: 22%; }
  .nuage { position: absolute; width: 110px; height: 32px; border-radius: 999px; background: rgb(255 255 255 / 80%); animation: derive 60s linear infinite; }
  .nuage::before, .nuage::after { content: ''; position: absolute; border-radius: 50%; background: inherit; }
  .nuage::before { top: -22px; left: 18px; width: 46px; height: 46px; }
  .nuage::after { top: -14px; left: 54px; width: 34px; height: 34px; }
  .n1 { top: 26%; left: -20%; }
  .n2 { top: 40%; left: -30%; opacity: 0.7; scale: 0.7; animation-duration: 90s; animation-delay: -40s; }
  .etoiles { position: absolute; inset: 0 0 45% 0; background-image: radial-gradient(1.2px 1.2px at 20% 30%, rgb(255 255 255 / 70%), transparent), radial-gradient(1px 1px at 70% 20%, rgb(255 255 255 / 55%), transparent), radial-gradient(1.4px 1.4px at 45% 65%, rgb(255 255 255 / 60%), transparent), radial-gradient(1px 1px at 85% 55%, rgb(255 255 255 / 45%), transparent); background-size: 173px 151px, 251px 199px, 337px 263px, 211px 241px; animation: scintille 6s ease-in-out infinite alternate; }
  .filante { position: absolute; top: 10%; left: 20%; width: 120px; height: 1.5px; border-radius: 2px; background: linear-gradient(90deg, rgb(255 255 255 / 0%), rgb(255 255 255 / 90%)); opacity: 0; transform: rotate(-24deg); animation: filante 14s ease-in 3s infinite; }
  .aurore { position: absolute; top: -12%; left: 30%; width: 70%; height: 45%; background: radial-gradient(ellipse at center, rgb(64 196 150 / 16%), transparent 70%); filter: blur(24px); animation: aurore 18s ease-in-out infinite alternate; }
  .neige { position: absolute; inset: 0; }
  .neige i { position: absolute; top: -100%; width: var(--taille); height: 100%; animation-name: tombe; animation-timing-function: linear; animation-iteration-count: infinite; }
  .neige i::after { content: ''; position: absolute; bottom: 0; left: 0; width: var(--taille); height: var(--taille); border-radius: 50%; background: rgb(255 255 255 / 80%); }
  .scene { position: absolute; left: 0; bottom: 0; width: 100%; height: 38%; }
  .fumee circle { opacity: 0; transform-box: fill-box; transform-origin: center; animation: fumee 6s ease-out infinite; }
  .fumee circle:nth-child(2) { animation-delay: 2s; }
  .fumee circle:nth-child(3) { animation-delay: 4s; }
  .fenetre { animation: veille 5s ease-in-out infinite alternate; }
  .guirlande { stroke: #ff5d73; animation: guirlande 1.6s steps(1) infinite; }
  .marque, .accroche, .pied { position: relative; }
  .logo { position: relative; display: inline-block; font-family: var(--f-titre); font-size: 28px; font-weight: 700; letter-spacing: -0.04em; line-height: 1; }
  .logo > span, h1 span { color: var(--c-accent); }
  .bonnet { position: absolute; top: -15px; left: -10px; width: 30px; transform: rotate(-14deg); }
  .accroche { display: flex; flex-direction: column; gap: 12px; margin: auto 0; }
  .surtitre, .pied { margin: 0; font-family: var(--f-mono); color: var(--c-gris); }
  .surtitre { font-size: 13px; }
  h1 { max-width: 14ch; margin: 0; font-family: var(--f-titre); font-size: clamp(32px, 3.4vw, 48px); font-weight: 700; letter-spacing: -0.04em; line-height: 1; }
  .atouts { margin: 0; max-width: 40ch; color: var(--c-gris); font-size: 16px; line-height: 1.45; }
  .pied { font-size: 11px; letter-spacing: 0.2em; text-transform: uppercase; }
  .ciel[data-ambiance='noel'] .pied { z-index: 1; color: #5c6a88; }
  .boule { position: absolute; right: 20px; bottom: 18px; z-index: 2; display: grid; place-items: center; width: 44px; height: 52px; padding: 4px; border: 0; border-radius: var(--r-s); background: transparent; color: #d8283f; cursor: pointer; transform-origin: 50% 0; transition: transform var(--d) var(--sortie), filter var(--d) var(--sortie); }
  .boule svg { width: 100%; height: 100%; }
  .boule:hover { transform: rotate(8deg); }
  .boule[aria-pressed='false'] { color: #8a8f99; filter: saturate(0); opacity: 0.7; }
  .boule:focus-visible { outline: 2px solid var(--c-encre); outline-offset: 2px; }
  @keyframes tombe { to { transform: translate3d(var(--derive), 100%, 0); } }
  @keyframes fumee { 0% { opacity: 0; transform: translate(0, 0) scale(0.6); } 20% { opacity: 0.5; } 100% { opacity: 0; transform: translate(18px, -70px) scale(1.8); } }
  @keyframes aurore { to { transform: translateX(-12%) scaleY(1.15); opacity: 0.7; } }
  @keyframes scintille { to { opacity: 0.6; } }
  @keyframes veille { to { fill: #ffb547; } }
  @keyframes flotte { to { transform: translateY(8px); } }
  @keyframes derive { to { transform: translateX(170vw); } }
  @keyframes filante { 0%, 90% { opacity: 0; transform: rotate(-24deg) translateX(0); } 93% { opacity: 1; } 100% { opacity: 0; transform: rotate(-24deg) translateX(320px); } }
  @keyframes guirlande { 0% { stroke: #ff5d73; } 33% { stroke: #ffd166; } 66% { stroke: #7fd1a2; } }
  @media (prefers-reduced-motion: reduce) { .neige, .fumee, .filante { display: none; } }
  :global(:root[data-motion='reduit']) .neige, :global(:root[data-motion='reduit']) .fumee, :global(:root[data-motion='reduit']) .filante { display: none; }
  @media (max-width: 900px) {
    .ciel { flex: none; min-height: 180px; padding: 24px 16px; border-right: 0; border-bottom: 1px solid var(--c-trait); }
    .accroche { margin: auto 0 0; }
    .atouts, .pied { display: none; }
    h1 { font-size: 28px; max-width: none; }
    .astre { top: 18%; left: auto; right: 72px; width: 44px; }
    .scene { display: none; }
    .boule { right: 12px; bottom: 12px; width: 32px; height: 40px; }
  }
</style>
