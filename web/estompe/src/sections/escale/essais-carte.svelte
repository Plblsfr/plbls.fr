<script lang="ts">
  let { label = '' }: { label?: string } = $props()
  export function cadrer() {}
</script>

<div role="region" aria-label={label}></div>
