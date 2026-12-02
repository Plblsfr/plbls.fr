<script lang="ts">
  const libelle = 'Chargement'
</script>

<span class="chargement" role="status" aria-label={libelle}><span class="chargement-anneau"></span></span>

<style>
  .chargement { display: inline-flex; justify-content: center; padding: 24px; opacity: 0; animation: chargement-apparait 0s linear 300ms forwards; }
  .chargement-anneau { width: 28px; height: 28px; border: 3px solid var(--trait); border-top-color: var(--rose-fonce); border-radius: 50%; animation: chargement-tourne 0.8s linear infinite; }
  @keyframes chargement-apparait { to { opacity: 1; } }
  @keyframes chargement-tourne { to { transform: rotate(1turn); } }
  @media (prefers-reduced-motion: reduce) { .chargement-anneau { animation-duration: 2.4s; } }
</style>
