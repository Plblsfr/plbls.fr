<script lang="ts">
  let { flocons = 48, scene = true }: { flocons?: number; scene?: boolean } = $props()

  const uid = $props.id()
  const neige = $derived(Array.from({ length: flocons }, () => ({
    gauche: Math.random() * 100,
    taille: 1.5 + Math.random() * 2.5,
    derive: Math.round(Math.random() * 40 - 20),
    duree: 9 + Math.random() * 10,
    delai: Math.random() * 18,
  })))

  const sapinsLoin: [number, number, number][] = [[40, 120, 30], [170, 135, 24], [300, 128, 26], [380, 140, 20], [820, 118, 30], [900, 105, 34]]
  const sapinsPres: [number, number, number][] = [[-6, 150, 44], [90, 170, 40], [200, 190, 30], [880, 150, 50], [960, 175, 40]]
</script>

<div class="decor-noel" aria-hidden="true">
  <div class="etoiles"></div>
  <div class="aurore"></div>
  <div class="neige">
    {#each neige as f, i (i)}
      <i style:left="{f.gauche}%" style:--taille="{f.taille}px" style:--derive="{f.derive}px" style:animation-duration="{f.duree}s" style:animation-delay="-{f.delai}s"></i>
    {/each}
  </div>
  {#if scene}
    <svg class="scene" viewBox="0 0 1000 300" preserveAspectRatio="xMidYMax slice" focusable="false">
      <defs>
        <symbol id="{uid}-sapin" viewBox="0 0 60 110">
          <rect x="26" y="92" width="8" height="18" fill="#2a1c12" />
          <path d="M30 0 46 30H14ZM30 20 52 58H8ZM30 46 60 94H0Z" fill="#1d4434" />
          <path d="M14 30H46M8 58H52M0 94H60" stroke="#e6edf7" stroke-width="3" stroke-dasharray="6 3" />
        </symbol>
        <linearGradient id="{uid}-sol" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#eef3fb" /><stop offset="1" stop-color="#c3cfe6" /></linearGradient>
        <radialGradient id="{uid}-lueur"><stop offset="0" stop-color="#ffcf6e" stop-opacity=".5" /><stop offset="1" stop-color="#ffcf6e" stop-opacity="0" /></radialGradient>
      </defs>
      <path d="M0 170C180 130 360 150 520 160S860 120 1000 150V300H0Z" fill="#1b2747" />
      {#each sapinsLoin as [x, y, l] (x)}<use href="#{uid}-sapin" {x} {y} width={l} height={l * 1.83} />{/each}
      <path d="M0 220C200 200 420 235 620 225S900 200 1000 215V300H0Z" fill="url(#{uid}-sol)" />
      <ellipse cx="660" cy="232" rx="130" ry="46" fill="url(#{uid}-lueur)" />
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
      {#each sapinsPres as [x, y, l] (x)}<use href="#{uid}-sapin" {x} {y} width={l} height={l * 1.83} />{/each}
    </svg>
  {/if}
</div>

<style>
  .decor-noel { position: absolute; inset: 0; z-index: 0; overflow: hidden; pointer-events: none; }
  .etoiles { position: absolute; inset: 0 0 45% 0; background-image: radial-gradient(1.2px 1.2px at 20% 30%, rgb(255 255 255 / 70%), transparent), radial-gradient(1px 1px at 70% 20%, rgb(255 255 255 / 55%), transparent), radial-gradient(1.4px 1.4px at 45% 65%, rgb(255 255 255 / 60%), transparent), radial-gradient(1px 1px at 85% 55%, rgb(255 255 255 / 45%), transparent); background-size: 173px 151px, 251px 199px, 337px 263px, 211px 241px; animation: scintille 6s ease-in-out infinite alternate; }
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
  @keyframes tombe { to { transform: translate3d(var(--derive), 100%, 0); } }
  @keyframes fumee { 0% { opacity: 0; transform: translate(0, 0) scale(0.6); } 20% { opacity: 0.5; } 100% { opacity: 0; transform: translate(18px, -70px) scale(1.8); } }
  @keyframes aurore { to { transform: translateX(-12%) scaleY(1.15); opacity: 0.7; } }
  @keyframes scintille { to { opacity: 0.6; } }
  @keyframes veille { to { fill: #ffb547; } }
  @keyframes guirlande { 0% { stroke: #ff5d73; } 33% { stroke: #ffd166; } 66% { stroke: #7fd1a2; } }
  @media (prefers-reduced-motion: reduce) { .neige, .fumee { display: none; } .etoiles, .aurore, .fenetre, .guirlande { animation: none; } }
  :global(:root[data-motion='reduit']) .neige, :global(:root[data-motion='reduit']) .fumee { display: none; }
  :global(:root[data-motion='reduit']) :is(.etoiles, .aurore, .fenetre, .guirlande) { animation: none; }
</style>
