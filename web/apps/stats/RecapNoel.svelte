<script lang="ts">
  import { untrack } from 'svelte'
  import type { Ecran } from './recap'
  import type { Recap } from './sablier'

  let { recap, ecrans, i }: { recap: Recap; ecrans: Ecran[]; i: number } = $props()

  const uid = $props.id()
  const PAS_LOIN = 14
  const PAS_MILIEU = 38
  const FENETRE = { colonnes: 7, pas: 38, haut: 46 }

  const neige = Array.from({ length: 54 }, (_, n) => ({
    gauche: (n * 61.8) % 100,
    taille: 2 + ((n * 7) % 5) * 0.9 + (n % 9 === 0 ? 3 : 0),
    derive: ((n * 37) % 70) - 35,
    duree: 7 + ((n * 13) % 11),
    delai: (n * 2.7) % 18,
  }))
  const flocons = Array.from({ length: 34 }, (_, n) => ({ x: 62 + ((n * 61.8) % 276), r: 1.6 + (n % 4) * 0.7, duree: 3.4 + ((n * 7) % 10) * 0.35, delai: (n * 0.47) % 5 }))
  const lettres = Array.from({ length: 9 }, (_, n) => ({ x: ((n * 111) % 300) - 95, y: -120 - ((n * 53) % 90), tour: ((n * 47) % 80) - 40, delai: 0.5 + n * 0.42 }))
  const boules = [[-22, 118, 'r'], [20, 126, 'o'], [-44, 182, 'o'], [2, 176, 'b'], [42, 188, 'r'], [-66, 254, 'r'], [-24, 246, 'b'], [22, 250, 'o'], [64, 258, 'b'], [-80, 316, 'o'], [-34, 322, 'r'], [14, 320, 'b'], [54, 326, 'r'], [88, 312, 'o']] as const

  const actives = $derived(new Set(recap.usage.by_day.filter((j) => j.seconds > 0).map((j) => Number(j.day.slice(8)))))
  const fenetres = $derived(Array.from({ length: Number(recap.to.slice(8)) }, (_, n) => {
    const reste = Math.floor(n / FENETRE.colonnes) === 4
    return { jour: n + 1, x: 71 + (n % FENETRE.colonnes) * FENETRE.pas + (reste ? FENETRE.pas * 2 : 0), y: 112 + Math.floor(n / FENETRE.colonnes) * FENETRE.haut, allumee: actives.has(n + 1) }
  }))
  const emoji = $derived(recap.highlights.find((h) => h.kind === 'top_emoji')?.emoji ?? '')
  const scenes = $derived(ecrans.slice(1))
  const rang = $derived(Math.max(0, i - 1))
  let courante = $state(0)
  let quittee = $state(-1)
  $effect.pre(() => {
    const suivante = rang
    untrack(() => { if (suivante !== courante) { quittee = courante; courante = suivante } })
  })
  const avancee = $derived(scenes.length > 1 ? rang / (scenes.length - 1) : 0)
</script>

{#snippet loup(dos = false)}
  <path d="M42 80C70 86 86 66 78 42C74 52 66 50 60 58C54 64 50 68 42 68Z" fill="#4c4468" /><path d="M78 42C74 52 66 50 62 56C70 62 78 60 80 56C81 51 80 46 78 42Z" fill="#fde8ef" />
  <path d="M30 26C14 34 8 60 9 82H51C52 60 46 34 30 26Z" fill="#3a3550" />
  {#if !dos}<path d="M30 38 42 56 38 82H22L18 56Z" fill="#fde8ef" />{/if}
  <path d="M8-8 25 5H35L52-8 53 14 62 25 50 28 45 36 30 46 15 36 10 28-2 25 7 14Z" fill="#3a3550" />
  <path d="M12-1 21 7 13 13ZM48-1 39 7 47 13Z" fill="#f3b3c8" />
  {#if !dos}<path d="M30 8 39 16 44 26 37 34 30 44 23 34 16 26 21 16Z" fill="#fde8ef" /><circle cx="20" cy="21" r="3.2" fill="#101010" /><circle cx="40" cy="21" r="3.2" fill="#101010" /><path d="M25 31 30 30 35 31 30 37Z" fill="#101010" />{/if}
  <path d="M13 40Q30 54 47 40L50 48Q30 63 10 48ZM38 50 48 70 39 73 31 54Z" fill="#c9304a" />
{/snippet}

{#snippet sapin(x: number, y: number, e: number)}
  <g transform="translate({x} {y}) scale({e})">
    <rect x="-5" y="-12" width="10" height="14" fill="#4a2a2c" />
    <path d="M0-112 24-70H12L38-38H22L48-8H-48L-22-38H-38L-12-70H-24Z" fill="#1f4a48" />
    <path d="M0-112-24-70H-12L-38-38H-22L-48-8H0Z" fill="#2c625a" />
    <path d="M0-112 13-89Q4-94 0-88Q-6-96-13-89ZM-38-38Q-26-46-20-38ZM48-8Q34-18 26-8ZM-48-8Q-36-17-26-8Z" fill="#f6eef6" />
  </g>
{/snippet}

<div class="noel" class:entre={i > 0} style:--rang={rang} style:--p={avancee} aria-hidden="true">
  <div class="monde">
    <div class="ciel soir"></div>
    <div class="ciel nuit" style:opacity={avancee > 0.1 && avancee < 1 ? 1 : 0}></div>
    <div class="ciel aube" style:opacity={avancee === 1 && scenes.length > 1 ? 1 : 0}></div>
    <svg class="etoiles" width="100%" height="60%" style:opacity={avancee > 0.1 && avancee < 1 ? 0.7 : 0.25}>
      <defs><pattern id="{uid}-etoiles" width="310" height="230" patternUnits="userSpaceOnUse"><g fill="#fff"><circle cx="24" cy="38" r="1.2" /><circle cx="96" cy="150" r="1.7" /><circle cx="150" cy="60" r="1" /><circle cx="212" cy="190" r="1.3" /><circle cx="266" cy="92" r="1.8" /><circle cx="288" cy="16" r="1" /><circle cx="52" cy="206" r="1" /></g></pattern></defs>
      <rect width="100%" height="100%" fill="url(#{uid}-etoiles)" />
    </svg>
    <svg class="lune" viewBox="0 0 100 100"><circle cx="50" cy="50" r="48" fill="#fff1dc" /><path d="M50 2A48 48 0 0 1 50 98A62 62 0 0 0 50 2Z" fill="#f1d3cf" /><circle cx="34" cy="38" r="8" fill="#f1d3cf" /><circle cx="46" cy="66" r="5" fill="#f1d3cf" /></svg>

    <svg class="plan loin" height="100%" style:width="{100 + PAS_LOIN * scenes.length}%" style:--pas="{PAS_LOIN}cqw">
      <defs><pattern id="{uid}-loin" width="900" height="260" patternUnits="userSpaceOnUse"><path d="M0 150 120 60 190 120 300 30 420 140 520 80 640 160 760 70 900 150V260H0Z" fill="#5d4a7d" /><path d="M300 30 336 63 312 74 296 60 276 66 262 61ZM120 60 150 86 128 92 112 80 92 81ZM760 70 790 90 768 98 752 88 730 90Z" fill="#b99cc4" /></pattern></defs>
      <rect width="100%" height="260" fill="url(#{uid}-loin)" />
    </svg>
    <svg class="plan milieu" height="100%" style:width="{100 + PAS_MILIEU * scenes.length}%" style:--pas="{PAS_MILIEU}cqw">
      <defs><pattern id="{uid}-milieu" width="1100" height="240" patternUnits="userSpaceOnUse"><path d="M0 130C140 80 250 90 390 126S640 160 770 116S980 84 1100 130V240H0Z" fill="#a58fbd" />{@render sapin(120, 116, 0.62)}{@render sapin(168, 112, 0.82)}{@render sapin(206, 116, 0.5)}{@render sapin(612, 152, 0.74)}{@render sapin(656, 152, 0.54)}{@render sapin(930, 112, 0.9)}{@render sapin(984, 116, 0.6)}</pattern></defs>
      <rect width="100%" height="240" fill="url(#{uid}-milieu)" />
    </svg>

    <div class="piste">
      {#each scenes as e, n (e.cle)}
        {@const la = i > 0 && n === rang}
        <div class="scene" class:la class:vu={la || n === quittee} style:left="{n * 100}%">
          <svg class="sol" viewBox="0 0 1000 200" preserveAspectRatio="none"><path d="M0 40C200 40 300 6 520 14S820 40 1000 40V200H0Z" fill="#f6eef6" /><path d="M0 96C240 96 380 60 620 74S860 96 1000 96V200H0Z" fill="#e2d3e6" /></svg>
          <svg class="objet" viewBox="0 0 400 400" data-scene={e.cle}>
            {#if e.cle === 'usage'}
              <ellipse cx="200" cy="386" rx="190" ry="14" fill="#cdbfdc" />
              <g class="fumee" fill="#e9dcec"><circle cx="300" cy="8" r="7" /><circle cx="300" cy="8" r="9" /><circle cx="300" cy="8" r="11" /></g>
              <rect x="286" y="18" width="28" height="60" fill="#7d2b3c" /><rect x="281" y="12" width="38" height="11" rx="5" fill="#f6eef6" />
              <rect x="56" y="86" width="288" height="302" fill="#a93a4c" /><rect x="286" y="86" width="58" height="302" fill="#8c2c40" />
              <path d="M200 10 368 100H32Z" fill="#6d2536" />
              <path d="M200-6C206-6 380 92 386 100C392 112 376 118 366 110Q352 100 340 110T312 108T284 106T256 108T228 104T200 108T172 104T144 108T116 106T88 108T60 110T34 110C24 118 8 112 14 100C20 92 194-6 200-6Z" fill="#f6eef6" />
              {#each fenetres as f (f.jour)}
                <g transform="translate({f.x} {f.y})" class="fenetre" class:allumee={f.allumee} style:--n={f.jour}>
                  <rect width="26" height="32" rx="3" fill="#4d1a2b" />
                  <rect class="feu" x="2" y="2" width="22" height="28" rx="2" fill="#ffcf6e" />
                  <path d="M13 2V30M2 15H24" stroke="#7d2b3c" stroke-width="1.6" />
                  <path d="M-2 33Q13 27 28 33V36H-2Z" fill="#f6eef6" />
                </g>
              {/each}
              <path d="M88 388V322A22 22 0 0 1 132 322V388Z" fill="#2c625a" /><circle cx="110" cy="332" r="12" fill="none" stroke="#7fb98d" stroke-width="6" /><circle cx="110" cy="345" r="3.5" fill="#ffcf6e" /><circle cx="124" cy="362" r="2.6" fill="#ffcf6e" />
            {:else if e.cle === 'entracte'}
              <path d="M60 60V384M268 60V384" stroke="#4a2a2c" stroke-width="9" stroke-linecap="round" />
              <rect x="44" y="70" width="240" height="160" rx="4" fill="#4a2a2c" /><rect x="52" y="78" width="224" height="144" fill="#2a1430" />
              <g class="film">
                <rect x="52" y="78" width="224" height="144" fill="#7d2b3c" />
                <path d="M92 222V118H236V222Z" fill="#4d1a2b" /><path d="M110 222V134H218V222Z" fill="#260d18" /><rect x="82" y="104" width="164" height="16" rx="3" fill="#f3b3c8" />
                <path class="flamme" d="M164 214C132 214 134 184 150 170C152 180 160 180 160 170C158 158 166 150 174 146C172 160 194 170 194 192C194 206 182 214 164 214Z" fill="#ff8a4c" />
                <path class="flamme petite" d="M165 214C148 214 150 198 160 188C163 196 170 192 170 184C180 192 182 214 165 214Z" fill="#ffd98a" />
                <path d="M126 216H202" stroke="#8a5238" stroke-width="11" stroke-linecap="round" />
                <path d="M112 120V146C112 152 104 156 98 152L96 146 104 140V120ZM218 120V146C218 152 226 156 232 152L234 146 226 140V120Z" fill="#c9304a" /><path d="M102 118H114V126H102ZM216 118H228V126H216Z" fill="#fff" />
              </g>
              <path class="faisceau" d="M356 350 276 78H52V222H276Z" fill="#fff1dc" />
              <path d="M40 72Q60 56 84 66T140 62T200 66T252 60T288 72V76H40Z" fill="#f6eef6" />
              <g transform="translate(112 300)">{@render loup(true)}</g><g transform="translate(192 324) scale(.72)">{@render loup(true)}</g>
              <path d="M108 388Q190 372 262 388Z" fill="#cdbfdc" />
              <path d="M372 394 386 366H402L416 394" stroke="#4a2a2c" stroke-width="6" stroke-linecap="round" fill="none" />
              {#each [[378, 316, 17], [412, 320, 14]] as [x, y, t] (x)}<g transform="translate({x} {y})"><circle r={t} fill="#8f7fae" /><g class="bobine"><circle r={t} fill="#8f7fae" />{#each [0, 120, 240] as a (a)}<circle cy={-t * 0.52} r={t * 0.27} fill="#2a1430" transform="rotate({a})" />{/each}</g></g>{/each}
              <rect x="366" y="334" width="60" height="34" rx="5" fill="#5d4a7d" /><rect x="354" y="342" width="14" height="16" rx="3" fill="#ffcf6e" />
            {:else if e.cle === 'messaging'}
              <ellipse cx="206" cy="388" rx="130" ry="12" fill="#cdbfdc" />
              {#each lettres as l, k (k)}
                <g transform="translate(180 214)"><g class="lettre" style:--x="{l.x}px" style:--y="{l.y}px" style:--tour="{l.tour}deg" style:animation-delay="{l.delai}s">
                  <rect x="-27" y="-18" width="54" height="36" rx="3" fill="#fff8f2" /><path d="M-27-16 0 6 27-16" fill="none" stroke="#d9b9c6" stroke-width="2.5" />
                  {#if emoji && k % 3 === 0}<text y="11" text-anchor="middle" font-size="18">{emoji}</text>{:else}<circle cy="4" r="6" fill="#c9304a" />{/if}
                </g></g>
              {/each}
              <rect x="192" y="290" width="22" height="98" fill="#4a2a2c" />
              <path d="M118 298V226A44 44 0 0 1 162 182H262A36 44 0 0 1 298 226V298Z" fill="#c9304a" /><path d="M118 298V226A44 44 0 0 1 206 226V298Z" fill="#8c2039" /><path d="M128 290V228A34 34 0 0 1 196 228V290Z" fill="#2a0f1c" />
              <path class="drapeau" d="M258 238V128H300V154H270V238Z" fill="#ffcf6e" />
              <path d="M110 212C116 176 146 166 166 170S244 166 270 172S306 196 304 214C292 204 284 214 274 204S246 208 236 200S206 210 196 200S168 206 158 200S128 216 110 212Z" fill="#f6eef6" />
              <g transform="translate(60 308)">{@render loup()}</g>
              <path d="M44 390Q92 376 142 390Z" fill="#e9dcec" />
            {:else if e.cle === 'virage'}
              <defs><linearGradient id="{uid}-phare"><stop stop-color="#fff1dc" /><stop offset="1" stop-color="#fff1dc" stop-opacity="0" /></linearGradient></defs>
              <path d="M-2400 372H2400V396H-2400Z" fill="#8f7fae" /><path class="route" d="M-2400 384H2400" stroke="#f6eef6" stroke-width="4" stroke-dasharray="34 26" />
              <g class="voiture"><g class="caisse">
                <path class="phare" d="M346 308 620 262V384L346 332Z" fill="url(#{uid}-phare)" />
                <path d="M84 338C76 338 74 330 76 318C80 298 96 294 118 292C138 258 156 246 196 246H232C264 246 280 262 298 290C330 292 350 300 350 324C350 334 346 338 338 338Z" fill="#c9304a" />
                <path d="M76 318H350C351 332 347 338 338 338H84C76 338 74 330 76 318Z" fill="#8c2039" />
                <path d="M138 290C152 266 166 258 190 258H200V290ZM212 258H230C254 258 266 268 280 290H212Z" fill="#ffe2b0" />
                <circle cx="342" cy="314" r="9" fill="#fff1dc" />
                <g transform="translate(118 236)"><path d="M190 0 146-30V-16L104-46V-22L58-54V-18H-6V14H58V44L104 16V34L146 14V26Z" fill="#1f4a48" /><path d="M190 0 146-30V-16L104-46V-22L58-54V0Z" fill="#2c625a" /><rect x="-26" y="-7" width="24" height="12" fill="#4a2a2c" /><path d="M20-20V24M124-36V28" stroke="#ffcf6e" stroke-width="4" /></g>
              </g>
              {#each [142, 290] as x (x)}<g transform="translate({x} 344)"><circle r="28" fill="#2a1430" /><g class="roue"><circle r="15" fill="#e9dcec" /><path d="M0-15V15M-15 0H15" stroke="#8f7fae" stroke-width="5" /></g></g>{/each}
              </g>
            {:else}
              <ellipse cx="200" cy="388" rx="180" ry="13" fill="#d9c6da" />
              <rect x="186" y="346" width="28" height="42" fill="#4a2a2c" />
              <g class="etages">
                <path d="M200 206 318 354Q200 378 82 354Z" fill="#1f4a48" /><path d="M200 206 200 366Q130 366 82 354Z" fill="#2c625a" />
                <path d="M200 138 294 276Q200 298 106 276Z" fill="#255550" /><path d="M200 138V287Q146 286 106 276Z" fill="#347065" />
                <path d="M200 60 264 196Q200 214 136 196Z" fill="#2c625a" /><path d="M200 60V205Q164 204 136 196Z" fill="#3d7d6f" />
              </g>
              <path class="guirlande" pathLength="1" d="M168 128Q206 152 236 136M146 196Q210 232 266 198M122 264Q204 306 284 262M98 338Q204 376 306 330" fill="none" stroke="#ffcf6e" stroke-width="4" stroke-linecap="round" />
              {#each boules as [x, y, c], k (k)}<g transform="translate({200 + x} {y})"><g class="boule" data-c={c} style:--n={k}><path d="M0-14V-8" stroke="#ffcf6e" stroke-width="3" /><circle r="10" /><circle cx="-3" cy="-3" r="2.6" fill="#fff" fill-opacity=".75" /></g></g>{/each}
              <g transform="translate(200 50)"><g class="rayons" stroke="#ffcf6e" stroke-width="4" stroke-linecap="round"><path d="M0-34V-48M0 34V46M34 0H48M-34 0H-48M24-24 34-34M-24-24-34-34M24 24 34 34M-24 24-34 34" /></g><path class="etoile" d="M0-28 8-9 28-8 12 5 18 25 0 14-18 25-12 5-28-8-8-9Z" fill="#ffcf6e" /></g>
              <g class="cadeau" style:--n={0}><rect x="52" y="330" width="62" height="56" rx="3" fill="#f3b3c8" /><path d="M83 330V386M52 352H114" stroke="#c9304a" stroke-width="9" /><path d="M83 330C66 306 54 326 83 330C100 306 112 326 83 330Z" fill="none" stroke="#c9304a" stroke-width="6" /></g>
              <g class="cadeau" style:--n={1}><rect x="272" y="342" width="78" height="44" rx="3" fill="#c9304a" /><path d="M311 342V386" stroke="#ffcf6e" stroke-width="9" /><path d="M311 342C294 320 282 338 311 342C328 320 340 338 311 342Z" fill="none" stroke="#ffcf6e" stroke-width="6" /></g>
              <g class="cadeau" style:--n={2}><rect x="118" y="352" width="44" height="34" rx="3" fill="#ffcf6e" /><path d="M140 352V386" stroke="#3a3550" stroke-width="7" /></g>
              <g transform="translate(226 306)">{@render loup()}</g>
            {/if}
          </svg>
        </div>
      {/each}
    </div>
    <div class="neige">{#each neige as f, n (n)}<i style:left="{f.gauche}%" style:--taille="{f.taille}px" style:--derive="{f.derive}px" style:animation-duration="{f.duree}s" style:animation-delay="-{f.delai}s"></i>{/each}</div>
  </div>

  <div class="salon">
    <svg class="ampoules" width="100%" height="64"><defs><pattern id="{uid}-ampoules" width="240" height="64" patternUnits="userSpaceOnUse"><path d="M0 8Q60 44 120 24T240 8" fill="none" stroke="#1f0a15" stroke-width="2.5" /><g><circle class="ampoule" cx="30" cy="27" r="6" fill="#ffcf6e" /><circle class="ampoule" cx="84" cy="38" r="6" fill="#f3b3c8" /><circle class="ampoule" cx="140" cy="26" r="6" fill="#8fd0b4" /><circle class="ampoule" cx="204" cy="20" r="6" fill="#ff7a6b" /></g></pattern></defs><rect width="100%" height="64" fill="url(#{uid}-ampoules)" /></svg>
    <div class="table"></div>
    <svg class="globe" viewBox="0 0 400 440">
      <defs>
        <clipPath id="{uid}-verre"><circle cx="200" cy="180" r="158" /></clipPath>
        <linearGradient id="{uid}-dedans" x2="0" y2="1"><stop offset="0" stop-color="#3b2f63" /><stop offset=".7" stop-color="#a4638c" /><stop offset="1" stop-color="#f0a9b8" /></linearGradient>
      </defs>
      <ellipse cx="200" cy="424" rx="170" ry="14" fill="#1f0a15" fill-opacity=".45" />
      <g class="secoue">
        <circle cx="200" cy="180" r="162" fill="#fff1dc" fill-opacity=".28" />
        <g clip-path="url(#{uid}-verre)">
          <rect x="40" y="20" width="320" height="320" fill="url(#{uid}-dedans)" />
          <circle cx="276" cy="96" r="24" fill="#fff1dc" />
          <path d="M40 240 110 176 160 222 230 150 300 226 360 184V340H40Z" fill="#6d5790" />
          <path d="M40 262Q130 226 220 256T360 246V340H40Z" fill="#a58fbd" />
          {@render sapin(96, 268, 0.8)}{@render sapin(312, 268, 1)}{@render sapin(134, 276, 0.5)}
          <rect x="168" y="222" width="92" height="66" fill="#a93a4c" /><path d="M156 230 214 180 272 230Z" fill="#6d2536" /><path d="M150 232 214 178 278 232" fill="none" stroke="#f6eef6" stroke-width="11" stroke-linecap="round" stroke-linejoin="round" />
          <rect x="180" y="240" width="24" height="24" rx="2" fill="#ffcf6e" /><path d="M192 240V264M180 252H204" stroke="#6d2536" stroke-width="2.5" /><rect x="222" y="244" width="24" height="44" fill="#4d1a2b" />
          <path d="M40 290Q140 262 240 284T360 276V340H40Z" fill="#f6eef6" />
          <g transform="translate(118 236) scale(.72)">{@render loup()}</g>
          <g fill="#fff">{#each flocons as f, n (n)}<circle class="flocon" cx={f.x} cy="14" r={f.r} style:animation-duration="{f.duree}s" style:animation-delay="-{f.delai}s" />{/each}</g>
        </g>
        <path d="M84 118A134 134 0 0 1 168 48" fill="none" stroke="#fff" stroke-opacity=".7" stroke-width="10" stroke-linecap="round" /><circle cx="72" cy="150" r="5" fill="#fff" fill-opacity=".7" />
        <path d="M104 316H296L318 404C320 414 314 420 304 420H96C86 420 80 414 82 404Z" fill="#7a4632" /><path d="M200 316H296L318 404C320 414 314 420 304 420H200Z" fill="#5a3028" /><rect x="96" y="308" width="208" height="16" rx="8" fill="#ffcf6e" />
        <rect x="150" y="346" width="100" height="42" rx="6" fill="#ffcf6e" /><text x="200" y="377" text-anchor="middle" font-size="28" font-weight="800" fill="#4d1a2b">{recap.period.slice(0, 4)}</text>
      </g>
    </svg>
  </div>
</div>

<style>
  :global(.sab-story[data-theme-recap='noel']) { --papier: #2a0f1f; --surface: #fff6ee; --encre: #fff6ee; --gris: #f0dbe4; --rose: #b8243f; --trait-fort: rgb(255 246 238 / 32%); isolation: isolate; }
  :global(.sab-story[data-theme-recap='noel'] .plbls-button) { border-color: transparent; background: #fff6ee; color: #4d1a2b; }
  :global(.sab-story[data-theme-recap='noel'] .plbls-button--contour) { background: #4d1a2b; color: #fff6ee; }
  :global(.sab-story[data-theme-recap='noel'] .sab-med) { background: #ffcf6e; color: #4d1a2b; }

  .noel { --ease: cubic-bezier(0.65, 0, 0.2, 1); --cx: 50%; --cy: 63.5%; position: absolute; inset: 0; z-index: -1; overflow: hidden; pointer-events: none; }
  .noel > div, .ciel, .piste, .neige { position: absolute; inset: 0; }
  .ciel, .etoiles { transition: opacity 1.4s linear; }
  .soir { background: linear-gradient(#2c2453, #7a4a7f 52%, #e998a8 84%); }
  .nuit { background: linear-gradient(#15122f, #2b2554 55%, #6b4a86 88%); }
  .aube { background: linear-gradient(#3a2a63, #8f4f7c 50%, #ffb48f 82%); }
  .etoiles { position: absolute; top: 0; left: 0; }
  .lune { position: absolute; top: 52%; right: 5%; width: clamp(54px, 9cqw, 120px); transform: translateY(calc(var(--p) * -6cqh)); transition: transform 1.4s var(--ease); }

  .plan { position: absolute; left: 0; max-width: none; height: 260px; transform: translateX(calc(var(--rang) * var(--pas) * -1)); transition: transform 1.15s var(--ease); }
  .loin { bottom: max(12%, 60px); }
  .milieu { bottom: max(4%, 10px); }
  .piste { transform: translateX(calc(var(--rang) * -100%)); transition: transform 1.15s var(--ease); }
  .scene { position: absolute; top: 0; bottom: 0; width: 100%; clip-path: inset(0 -1px); visibility: hidden; transition: visibility 0s 1.15s; }
  .scene.la { visibility: visible; transition: none; }
  .sol { position: absolute; max-width: none; left: -1px; bottom: 0; width: calc(100% + 2px); height: 17%; }
  .objet { position: absolute; bottom: 5%; left: 50%; height: min(44%, 92cqw); aspect-ratio: 1; overflow: visible; transform: translateX(-50%); }

  .neige i { position: absolute; top: -100%; width: var(--taille); height: 100%; animation: tombe linear infinite; }
  .neige i::after { content: ''; position: absolute; bottom: 0; left: 0; width: var(--taille); height: var(--taille); border-radius: 50%; background: #fff; opacity: 0.6; }

  .salon { background: linear-gradient(#5a1a33, #7d2b3c 60%, #7d2b3c); transition: visibility 0s 1.15s; }
  .table { position: absolute; inset: auto 0 0; height: 15%; background: linear-gradient(#4a2230, #2a0f1f); }
  .ampoules { position: absolute; top: 0; left: 0; }
  .ampoule { animation: clignote 1.8s steps(1) infinite; }
  .ampoule:nth-child(even) { animation-delay: -0.9s; }
  .globe { position: absolute; bottom: 7%; left: 50%; height: min(50%, 96cqw); aspect-ratio: 400 / 440; margin-left: 0; transform: translateX(-50%); transform-origin: 50% 41%; transition: transform 1.15s cubic-bezier(0.7, 0, 0.6, 1); }
  .secoue { transform-origin: 200px 420px; animation: secoue 1.5s 0.35s ease-in-out both; }
  .flocon { animation: flocon linear infinite; }
  .entre .salon { visibility: hidden; }
  .entre .globe { transform: translateX(-50%) scale(3.4); }
  .monde { z-index: 1; clip-path: circle(0 at var(--cx) var(--cy)); transition: clip-path 1s 0.15s cubic-bezier(0.7, 0, 0.6, 1); }
  .entre .monde { clip-path: circle(150% at var(--cx) var(--cy)); }

  .feu, .faisceau, .film, .lettre, .boule, .etoile, .rayons, .guirlande, .fumee circle { opacity: 0; }
  .etages path, .cadeau, .etoile, .rayons, .roue, .bobine, .flamme, .drapeau, .fumee circle, .boule { transform-box: fill-box; transform-origin: center; }
  .vu .allumee .feu { animation: allume 0.45s calc(0.75s + var(--n) * 45ms) steps(3) both; }
  .vu .fumee circle { animation: fumee 5s ease-out infinite; }
  .fumee circle:nth-child(2) { animation-delay: 1.7s !important; }
  .fumee circle:nth-child(3) { animation-delay: 3.4s !important; }

  .vu .faisceau { animation: faisceau 0.5s 0.9s steps(4) both, vacille 2.3s 1.4s steps(5) infinite alternate; }
  .vu .film { animation: allume 0.5s 0.95s steps(4) both; }
  .vu .flamme { transform-origin: 50% 100%; animation: flamme 0.7s ease-in-out infinite alternate; }
  .vu .petite { animation-duration: 0.45s; }
  .vu .bobine { animation: roule 2.2s linear infinite; }

  .vu .lettre { animation: envol 3.8s cubic-bezier(0.2, 0.7, 0.4, 1) infinite; }
  .drapeau { transform-origin: 20% 100%; }
  .vu .drapeau { animation: leve 0.7s 0.7s var(--ressort) both; }

  .vu .voiture { animation: arrive 1.7s 0.3s cubic-bezier(0.16, 1, 0.3, 1) both; }
  .vu .caisse { animation: cahote 0.34s ease-in-out infinite alternate; }
  .vu .roue { animation: roule 0.6s linear infinite; }
  .vu .route { animation: route 0.5s linear infinite; }
  .phare { opacity: 0.42; }

  .vu .etages path { animation: pousse 0.6s var(--ressort) both; transform-origin: 50% 100%; }
  .vu .etages path:nth-child(n + 1) { animation-delay: 0.45s; }
  .vu .etages path:nth-child(n + 3) { animation-delay: 0.62s; }
  .vu .etages path:nth-child(n + 5) { animation-delay: 0.79s; }
  .guirlande { stroke-dasharray: 1; }
  .vu .guirlande { animation: deroule 1.1s 1.2s ease-out both; }
  .vu .boule { animation: pose 0.55s calc(1.5s + var(--n) * 55ms) var(--ressort) both; }
  .boule[data-c='r'] { fill: #e2415c; }
  .boule[data-c='o'] { fill: #ffcf6e; }
  .boule[data-c='b'] { fill: #f3b3c8; }
  .vu .etoile { animation: etoile 0.8s 2.2s var(--ressort) both; }
  .vu .rayons { animation: rayons 2.4s 2.5s ease-out infinite; }
  .vu .cadeau { animation: tombe-la 0.6s calc(0.9s + var(--n) * 120ms) cubic-bezier(0.34, 1.4, 0.64, 1) both; }

  :global(.sab-story[data-theme-recap='noel'] .sab-story-corps) { justify-content: flex-start; gap: clamp(8px, 2.2vh, 22px); padding-top: clamp(0px, 2vh, 24px); }
  :global(.sab-story[data-theme-recap='noel'] .sab-story-xl) { font-size: clamp(38px, min(15cqw, 9vh), 110px); line-height: 1; }
  :global(.sab-story[data-theme-recap='noel'] .sab-story-t) { font-size: clamp(20px, min(6.6cqw, 4vh), 46px); }
  :global(.sab-story[data-theme-recap='noel'] .sab-story-p) { font-size: clamp(15px, min(2cqw, 2.4vh), 20px); }
  :global(.sab-story[data-theme-recap='noel'] .sab-story-corps > *) { animation: sab-monte 0.7s 0.45s cubic-bezier(0.16, 1, 0.3, 1) both; }
  :global(.sab-story[data-theme-recap='noel'] .sab-story-corps > :nth-child(2)) { animation-delay: 0.52s; }
  :global(.sab-story[data-theme-recap='noel'] .sab-story-corps > :nth-child(3)) { animation-delay: 0.64s; }
  :global(.sab-story[data-theme-recap='noel'] .sab-story-corps > :nth-child(n + 4)) { animation-delay: 0.76s; }
  :global(.sab-story[data-theme-recap='noel'] .sab-hl--pose) { animation-delay: 1s; }

  @keyframes -global-sab-monte { from { opacity: 0; transform: translateY(38px); } to { opacity: 1; transform: none; } }
  @keyframes tombe { to { transform: translate3d(var(--derive), 100%, 0); } }
  @keyframes flocon { to { transform: translate(14px, 290px); } }
  @keyframes secoue { 0%, 100% { transform: none; } 12% { transform: rotate(-7deg); } 28% { transform: rotate(6deg); } 44% { transform: rotate(-5deg); } 60% { transform: rotate(3.5deg); } 78% { transform: rotate(-1.5deg); } }
  @keyframes clignote { 50% { opacity: 0.35; } }
  @keyframes allume { from { opacity: 0; } to { opacity: 1; } }
  @keyframes faisceau { from { opacity: 0; } to { opacity: 0.16; } }
  @keyframes vacille { from { opacity: 0.16; } to { opacity: 0.09; } }
  @keyframes flamme { from { transform: scale(1, 0.9) skewX(-4deg); } to { transform: scale(0.94, 1.1) skewX(5deg); } }
  @keyframes roule { to { transform: rotate(360deg); } }
  @keyframes fumee { 0% { opacity: 0; transform: scale(0.6); } 20% { opacity: 0.7; } 100% { opacity: 0; transform: translate(26px, -74px) scale(2.2); } }
  @keyframes envol { 0% { opacity: 0; transform: translate(0, 16px) scale(0.3); } 12% { opacity: 1; } 70% { opacity: 1; } 100% { opacity: 0; transform: translate(var(--x), var(--y)) rotate(var(--tour)) scale(1.05); } }
  @keyframes leve { from { transform: rotate(88deg); } to { transform: none; } }
  @keyframes arrive { from { transform: translateX(-130cqw); } to { transform: none; } }
  @keyframes cahote { to { transform: translateY(-2.5px) rotate(0.35deg); } }
  @keyframes route { to { stroke-dashoffset: 60; } }
  @keyframes pousse { from { opacity: 0; transform: scale(0.3, 0); } to { opacity: 1; transform: none; } }
  @keyframes deroule { from { opacity: 1; stroke-dashoffset: 1; } to { opacity: 1; stroke-dashoffset: 0; } }
  @keyframes pose { from { opacity: 0; transform: translateY(-34px) scale(0.3); } to { opacity: 1; transform: none; } }
  @keyframes etoile { from { opacity: 0; transform: scale(0) rotate(-140deg); } to { opacity: 1; transform: none; } }
  @keyframes rayons { 0% { opacity: 0; transform: scale(0.6); } 30% { opacity: 1; } 70%, 100% { opacity: 0; transform: scale(1.5); } }
  @keyframes tombe-la { from { opacity: 0; transform: translateY(-120px); } to { opacity: 1; transform: none; } }

  @media (max-height: 700px) { .plan { height: 170px; } .lune { display: none; } .objet { height: min(36%, 92cqw); } .globe { height: min(46%, 96cqw); } }
  @media (min-width: 860px), (orientation: landscape) and (max-height: 520px) {
    .noel { --cx: calc(max(5%, 50% - 620px) * -1 + 100% - 35.5vh); --cy: 47%; }
    .objet, .globe { left: auto; right: max(5%, calc(50% - 620px)); height: min(72%, 44cqw); transform: none; }
    .globe { height: min(78%, 46cqw); }
    .entre .globe { transform: scale(3.4); }
    .lune { display: block; top: 34%; transform: translateY(calc(var(--p) * -22cqh)); }
    .plan { height: 260px; transform-origin: 0 100%; }
    :global(.sab-story[data-theme-recap='noel'] .sab-story-corps) { justify-content: center; max-width: 1240px; padding: 0 44cqw 24vh 0; }
    :global(.sab-story[data-theme-recap='noel'] .sab-story-xl) { font-size: clamp(38px, min(7cqw, 14vh), 116px); }
    :global(.sab-story[data-theme-recap='noel'] .sab-story-t) { font-size: clamp(19px, min(3cqw, 5.4vh), 40px); }
  }
  @media (max-height: 520px) {
    .plan { height: 130px; }
    :global(.sab-story[data-theme-recap='noel'] .sab-story-corps) { justify-content: flex-start; padding-bottom: 0; padding-right: 46cqw; }
    :global(.sab-story[data-theme-recap='noel']) { gap: 4px; padding-top: calc(10px + env(safe-area-inset-top)); padding-bottom: calc(8px + env(safe-area-inset-bottom)); }
  }

  @media (prefers-reduced-motion: reduce) {
    .neige, .flocon, .fumee, .rayons { display: none; }
    .noel, .noel :global(*) { animation-duration: 1ms !important; animation-delay: 0s !important; animation-iteration-count: 1 !important; transition: none !important; }
    .noel .lettre { opacity: 1; transform: translate(var(--x), var(--y)) rotate(var(--tour)); animation: none !important; }
    :global(.sab-story[data-theme-recap='noel'] .sab-story-corps > *) { animation: none; }
  }
  :global(:root[data-motion='reduit']) :is(.neige, .flocon, .fumee, .rayons) { display: none; }
  :global(:root[data-motion='reduit']) .noel, :global(:root[data-motion='reduit'] .noel *) { animation-duration: 1ms !important; animation-delay: 0s !important; animation-iteration-count: 1 !important; transition: none !important; }
  :global(:root[data-motion='reduit']) .noel .lettre { opacity: 1; transform: translate(var(--x), var(--y)) rotate(var(--tour)); animation: none !important; }
  :global(:root[data-motion='reduit'] .sab-story[data-theme-recap='noel'] .sab-story-corps > *) { animation: none; }
</style>
