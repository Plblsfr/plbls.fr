<script lang="ts">
  import { prefs } from '../../lib/prefs.svelte'
  import { evenements } from '../../lib/evenement.svelte'
  import { surtitreDu } from '../../lib/evenement'
  import SceneNoel from '../../components/evenements/SceneNoel.svelte'
  import BouleDecor from '../../components/evenements/BouleDecor.svelte'

  let sombreSysteme = $state(typeof matchMedia === 'function' && matchMedia('(prefers-color-scheme: dark)').matches)

  $effect(() => {
    if (typeof matchMedia !== 'function') return
    const mq = matchMedia('(prefers-color-scheme: dark)')
    const suivre = () => { sombreSysteme = mq.matches }
    mq.addEventListener('change', suivre)
    return () => mq.removeEventListener('change', suivre)
  })

  const noel = $derived(evenements.decor === 'noel')
  const nuit = $derived(noel || prefs.theme === 'dark' || prefs.theme === 'oled' || (prefs.theme === 'auto' && sombreSysteme))
  const ambiance = $derived(noel ? 'noel' : nuit ? 'nuit' : 'jour')
  const surtitre = $derived(evenements.decor ? surtitreDu(new Date(`${evenements.jour}T12:00`), evenements.actif) || 'plbls.fr · connexion' : 'plbls.fr · connexion')
  const message = $derived(evenements.decor ? evenements.actif?.message ?? '' : '')
</script>

<section class="ciel" data-ambiance={ambiance} aria-labelledby="connexion-titre">
  <div class="decor" aria-hidden="true">
    <div class="astre"></div>
    {#if noel}
      <div class="filante"></div>
      <SceneNoel />
    {:else if nuit}
      <div class="etoiles"></div>
      <div class="filante"></div>
    {:else}
      <div class="nuage n1"></div>
      <div class="nuage n2"></div>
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
    <p class="atouts">{message || 'Messages, vocal, films et musique, à quelques-uns.'}</p>
  </div>

  <p class="pied">Accès accordé par l'administrateur</p>

  <BouleDecor class="ciel-boule" />
</section>

<style>
  .ciel { --c-encre: #16130f; --c-gris: #6a635c; --c-accent: #a3304f; --c-points: rgb(22 19 15 / 10%); --c-trait: rgb(22 19 15 / 8%); position: relative; flex: 1 1 560px; min-width: 0; display: flex; flex-direction: column; gap: 32px; padding: 48px 56px; overflow: hidden; isolation: isolate; color: var(--c-encre); background: linear-gradient(180deg, #f6efe4 0%, #f7f3ee 55%, #fbe9ee 100%); border-right: 1px solid var(--c-trait); }
  .ciel[data-ambiance='nuit'] { --c-encre: #e9edf5; --c-gris: #8e97aa; --c-accent: #f39abb; --c-points: rgb(255 255 255 / 9%); --c-trait: rgb(255 255 255 / 6%); background: linear-gradient(180deg, #0b1124 0%, #111a35 55%, #151d38 100%); }
  .ciel[data-ambiance='noel'] { --c-encre: #e9edf5; --c-gris: #a3adc2; --c-accent: #f39abb; --c-points: rgb(255 255 255 / 7%); --c-trait: rgb(255 255 255 / 6%); background: linear-gradient(180deg, #0b1124 0%, #111a35 50%, #18244a 100%); }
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
  .marque, .accroche, .pied { position: relative; }
  .logo { position: relative; display: inline-block; font-family: var(--f-titre); font-size: 28px; font-weight: 700; letter-spacing: -0.04em; line-height: 1; }
  .logo > span, h1 span { color: var(--c-accent); }
  .bonnet { position: absolute; top: -15px; left: -10px; width: 30px; transform: rotate(-14deg); }
  .ciel[data-ambiance='noel'] .pied { z-index: 1; color: #5c6a88; }
  .ciel :global(.ciel-boule) { position: absolute; right: 20px; bottom: 18px; z-index: 2; }
  .accroche { display: flex; flex-direction: column; gap: 12px; margin: auto 0; }
  .surtitre, .pied { margin: 0; font-family: var(--f-mono); color: var(--c-gris); }
  .surtitre { font-size: 13px; }
  h1 { max-width: 14ch; margin: 0; font-family: var(--f-titre); font-size: clamp(32px, 3.4vw, 48px); font-weight: 700; letter-spacing: -0.04em; line-height: 1; }
  .atouts { margin: 0; max-width: 40ch; color: var(--c-gris); font-size: 16px; line-height: 1.45; }
  .pied { font-size: 11px; letter-spacing: 0.2em; text-transform: uppercase; }
  @keyframes scintille { to { opacity: 0.6; } }
  @keyframes flotte { to { transform: translateY(8px); } }
  @keyframes derive { to { transform: translateX(170vw); } }
  @keyframes filante { 0%, 90% { opacity: 0; transform: rotate(-24deg) translateX(0); } 93% { opacity: 1; } 100% { opacity: 0; transform: rotate(-24deg) translateX(320px); } }
  @media (prefers-reduced-motion: reduce) { .filante { display: none; } }
  :global(:root[data-motion='reduit']) .filante { display: none; }
  @media (max-width: 900px) {
    .ciel { flex: none; min-height: 180px; padding: 24px 16px; border-right: 0; border-bottom: 1px solid var(--c-trait); }
    .accroche { margin: auto 0 0; }
    .atouts, .pied { display: none; }
    h1 { font-size: 28px; max-width: none; }
    .astre { top: 18%; left: auto; right: 72px; width: 44px; }
    .ciel :global(.scene) { display: none; }
    .ciel :global(.ciel-boule) { right: 12px; bottom: 12px; width: 32px; height: 40px; }
  }
</style>
