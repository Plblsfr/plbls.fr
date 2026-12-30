<script lang="ts">
  import { Bouton } from '@plbls/ui-svelte'
  import { notify } from '../../socle/lib/ui'
  import { entracte } from './entracte.svelte'

  let { texte = 'Être prévenu des demandes', class: classe = '', onrefus }: { texte?: string; class?: string; onrefus?: () => void } = $props()

  let busy = $state(false)
  async function activer() {
    busy = true
    const oui = await entracte.enablePush().catch(() => false)
    busy = false
    if (oui) notify.ok('Tu seras prévenu de l’avancée des demandes.')
    else if (onrefus) onrefus()
    else notify.fail('Les notifications ne sont pas disponibles sur cet appareil ou ont été refusées.')
  }
</script>

<Bouton variante="contour" compact icone="cloche" class={classe} occupe={busy} onclick={() => void activer()}>{texte}</Bouton>
