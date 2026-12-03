<script lang="ts">
  let { src, alt, charger }: { src: string; alt: string; charger: (src: string) => Promise<string | null> } = $props()

  const externe = $derived(/^https?:\/\//i.test(src))
  let url = $state<string | null>(null)
  let echec = $state(false)

  $effect(() => {
    const s = src
    url = null
    echec = false
    if (/^https?:\/\//i.test(s)) { echec = true; return }
    let vivant = true
    void charger(s).then((u) => { if (!vivant) return; if (u) url = u; else echec = true })
    return () => { vivant = false }
  })
</script>

{#if url}
  <img class="grf-img" src={url} {alt} loading="lazy" />
{:else if echec}
  <span class="grf-img-absente">{externe ? `Image externe non chargée : ${src}` : 'Image indisponible hors ligne'}{alt ? ` · ${alt}` : ''}</span>
{:else}
  <span class="grf-img-absente" aria-busy="true">Chargement de l’image…</span>
{/if}
