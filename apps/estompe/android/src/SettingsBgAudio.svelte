<script lang="ts">
  import { Interrupteur } from '@plbls/ui-svelte'
  import { bgAudio, setBgAudio } from './bgaudio.svelte'
</script>

<Interrupteur checked={bgAudio.on} onchange={(coche) => setBgAudio(coche)}>Son de 2Gether en arrière-plan, écran éteint (expérimental)</Interrupteur>
<p class="v-note">Garde le lecteur actif quand tu quittes l'application, sans fenêtre flottante, avec une notification de lecture. Ce mode est contraire aux conditions du lecteur intégré de YouTube (lecteur visible) : YouTube peut mettre la lecture en pause ou limiter le lecteur, et la batterie est davantage sollicitée. La notification indique si la lecture est interrompue. Réglage propre à cet appareil ; l'image dans l'image reste le mode conseillé.</p>
