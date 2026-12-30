<script lang="ts">
  import { source } from './api'
  import { cadrage } from './vues'

  let { id, box }: { id: string | null; box: (number | null)[] } = $props()

  let url = $state('')

  $effect(() => {
    url = ''
    const m = id
    if (!m) return
    let fini = false
    source(m, 'preview').catch(() => source(m, 'thumbnail')).then((u) => { if (!fini) url = u }, () => {})
    return () => { fini = true }
  })
</script>

<span class="pel-visage" style={url ? `background-image: url("${url}"); ${cadrage(box)}` : ''} aria-hidden="true"></span>
