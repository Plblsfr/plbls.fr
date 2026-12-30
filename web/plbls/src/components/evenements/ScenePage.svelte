<script lang="ts">
  import type { Decor } from '../../../../socle/lib/evenement'
  import Particules from './Particules.svelte'
  import SceneNoel from './SceneNoel.svelte'

  let { decor, compact = false }: { decor: Decor; compact?: boolean } = $props()
</script>

<div class="scene-page" class:compact data-decor={decor} aria-hidden="true">
  <div class="astre-fete"></div>
  {#if decor === 'noel'}
    <div class="filante"></div>
    <SceneNoel flocons={compact ? 18 : 48} />
  {:else}
    {#if decor === 'halloween'}
      <svg class="chauve-souris" viewBox="0 0 40 16" focusable="false"><path d="M20 8c-3-6-9-7-14-4 3 0 5 2 5 4-3-1-7 0-11 3 6 0 11 1 15 4 1-3 3-5 5-7 2 2 4 4 5 7 4-3 9-4 15-4-4-3-8-4-11-3 0-2 2-4 5-4-5-3-11-2-14 4Z" /></svg>
    {/if}
    <Particules {decor} fond nombre={compact ? 8 : 18} />
    <svg class="scene" viewBox="0 0 1000 300" preserveAspectRatio="xMidYMax slice" focusable="false">
      {#if decor === 'valentin'}
        <path d="M0 190C200 160 400 175 560 185S860 160 1000 175V300H0Z" fill="#3a1236" />
        <path d="M0 235C220 220 460 245 660 238S900 225 1000 232V300H0Z" fill="#26091f" />
        <rect x="560" y="200" width="120" height="8" rx="3" fill="#6b3a2a" />
        <rect x="568" y="208" width="6" height="26" fill="#6b3a2a" />
        <rect x="666" y="208" width="6" height="26" fill="#6b3a2a" />
        <rect x="740" y="140" width="4" height="96" fill="#4a2a3a" />
        <circle class="lampe" cx="742" cy="138" r="30" fill="#ffd38a" fill-opacity=".18" />
        <circle cx="742" cy="138" r="10" fill="#ffd38a" />
      {:else if decor === 'paques'}
        <path d="M0 180C200 150 380 165 540 172S860 150 1000 165V300H0Z" fill="#a9d68f" />
        <path d="M0 225C220 210 460 238 660 230S900 215 1000 222V300H0Z" fill="#7fbf6a" />
        <ellipse cx="300" cy="232" rx="14" ry="18" fill="#f7bacd" />
        <ellipse cx="330" cy="238" rx="12" ry="15" fill="#bfdcfa" />
        <ellipse cx="640" cy="228" rx="13" ry="17" fill="#ffd166" />
        <ellipse cx="668" cy="236" rx="11" ry="14" fill="#c9e7b5" stroke="#8fbf7a" />
        <g fill="#fff"><circle cx="160" cy="210" r="5" /><circle cx="480" cy="250" r="5" /><circle cx="820" cy="214" r="5" /></g>
      {:else if decor === 'halloween'}
        <path d="M0 185C180 150 380 168 540 176S860 150 1000 168V300H0Z" fill="#1c0f2c" />
        <path d="M0 232C220 218 460 244 660 236S900 222 1000 230V300H0Z" fill="#0f0818" />
        <path d="M180 232V150M180 175 150 150M180 165 214 136M180 190 206 176" stroke="#0f0818" stroke-width="7" stroke-linecap="round" fill="none" />
        <ellipse cx="620" cy="236" rx="26" ry="20" fill="#ff8a1f" />
        <path d="M620 216v-8" stroke="#3b5d2a" stroke-width="4" />
        <path class="lueur" d="M608 232l6-5 3 5ZM624 232l6-5 3 5ZM606 242q14 8 28 0" fill="#ffd38a" stroke="#ffd38a" stroke-width="2" />
        <ellipse cx="690" cy="242" rx="16" ry="12" fill="#e9761a" />
      {/if}
    </svg>
  {/if}
</div>

<style>
  .scene-page { position: absolute; inset: 0; pointer-events: none; }
  .astre-fete { position: absolute; top: 14%; left: 68%; width: clamp(64px, 7vw, 96px); aspect-ratio: 1; border-radius: 50%; animation: flotte 9s ease-in-out infinite alternate; }
  .compact .astre-fete { top: 12%; left: 70%; width: 15%; }
  [data-decor='noel'] .astre-fete { background: radial-gradient(circle at 38% 36%, #fff 0%, #e6ecf6 62%, #c9d3e6 100%); box-shadow: 0 0 60px 18px rgb(190 210 255 / 22%); }
  [data-decor='noel'] .astre-fete::before, [data-decor='noel'] .astre-fete::after { content: ''; position: absolute; border-radius: 50%; background: rgb(160 175 205 / 45%); }
  .astre-fete::before { top: 30%; left: 28%; width: 16%; height: 16%; }
  .astre-fete::after { top: 52%; left: 56%; width: 22%; height: 22%; }
  [data-decor='valentin'] .astre-fete { background: radial-gradient(circle, #ffd7c4 0%, #ff9fa0 60%, #e8678a 100%); box-shadow: 0 0 90px 30px rgb(255 140 160 / 30%); }
  [data-decor='paques'] .astre-fete { background: radial-gradient(circle, #fff3c4 0%, #ffd166 45%, #ffb347 100%); box-shadow: 0 0 0 18px rgb(255 196 92 / 16%), 0 0 100px 30px rgb(255 180 80 / 30%); }
  [data-decor='halloween'] .astre-fete { background: radial-gradient(circle at 40% 38%, #ffe2a8 0%, #ffb347 60%, #e9761a 100%); box-shadow: 0 0 90px 30px rgb(255 150 60 / 28%); }
  .chauve-souris { position: absolute; top: 24%; left: 58%; width: 44px; fill: #0f0818; animation: vole 7s ease-in-out infinite alternate; }
  .compact .chauve-souris { width: 24px; }
  .scene { position: absolute; left: 0; bottom: 0; width: 100%; height: 38%; }
  .lampe, .lueur { animation: veille 3s ease-in-out infinite alternate; }
  .filante { position: absolute; top: 10%; left: 20%; width: 120px; height: 1.5px; border-radius: 2px; background: linear-gradient(90deg, rgb(255 255 255 / 0%), rgb(255 255 255 / 90%)); opacity: 0; transform: rotate(-24deg); animation: filante 14s ease-in 3s infinite; }
  @keyframes flotte { to { transform: translateY(8px); } }
  @keyframes vole { to { transform: translate(-24px, 10px) rotate(-6deg); } }
  @keyframes veille { to { opacity: 0.6; } }
  @keyframes filante { 0%, 90% { opacity: 0; transform: rotate(-24deg) translateX(0); } 93% { opacity: 1; } 100% { opacity: 0; transform: rotate(-24deg) translateX(320px); } }
  @media (prefers-reduced-motion: reduce) { .filante { display: none; } .astre-fete, .chauve-souris, .lampe, .lueur { animation: none; } }
  :global(:root[data-motion='reduit']) .filante { display: none; }
  :global(:root[data-motion='reduit']) :is(.astre-fete, .chauve-souris, .lampe, .lueur) { animation: none; }
  @media (max-width: 900px) { .scene-page:not(.compact) .astre-fete { top: 18%; left: auto; right: 72px; width: 44px; } .scene-page:not(.compact) :is(.chauve-souris, .scene) { display: none; } }
</style>
