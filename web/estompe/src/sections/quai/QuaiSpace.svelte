<script lang="ts">
  import Icon from '../../components/Icon.svelte'
  import { app } from '../../lib/store.svelte'
  import { QuaiEcrans } from './adaptateur'

  let { section, id, onmenu }: { section?: string; id?: string; onmenu: () => void } = $props()
</script>

<header class="main-head main-head--service">
  <button class="ib burger" onclick={onmenu} aria-label="Menu"><Icon name="menu" /></button>
  <h1>Quai</h1>
</header>
<QuaiEcrans {section} {id} permissions={app.quai} />
