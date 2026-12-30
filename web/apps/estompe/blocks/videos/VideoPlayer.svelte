<script lang="ts">
  import Lecteur from '../../../../socle/components/Lecteur.svelte'
  import type { Range } from '../../../../socle/lib/lecteur'

  let { src, poster, autoplay = false, onerror }: { src: string; poster?: string; autoplay?: boolean; onerror?: () => void } = $props()

  let video: HTMLVideoElement
  let paused = $state(true)
  let attente = $state(false)
  let time = $state(0)
  let duration = $state(0)
  let volume = $state(100)
  let muet = $state(false)
  let tampon = $state.raw<Range[]>([])

  $effect(() => { video.volume = volume / 100; video.muted = muet })

  const toggle = () => (video.paused ? void video.play().catch(() => {}) : video.pause())
  const seek = (s: number) => { video.currentTime = s; time = s }
  const lireTampon = () => { const b = video.buffered; tampon = Array.from({ length: b.length }, (_, i): Range => [b.start(i), b.end(i)]) }
</script>

<Lecteur classe="clip-lecteur" compact lecture={!paused} position={time} duree={duration} {tampon} bind:volume bind:muet ontoggle={toggle} onseek={seek}
  centre={paused ? 'lecture' : attente ? 'chargement' : null}>
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions, a11y_media_has_caption -->
  <video bind:this={video} {src} {poster} {autoplay} preload="metadata" playsinline bind:paused bind:duration onclick={toggle} {onerror}
    ontimeupdate={() => (time = video.currentTime)} onprogress={lireTampon} onwaiting={() => (attente = true)} onplaying={() => (attente = false)}></video>
</Lecteur>
