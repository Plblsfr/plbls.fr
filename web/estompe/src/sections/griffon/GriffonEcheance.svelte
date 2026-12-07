<script lang="ts">
  import { untrack } from 'svelte'
  import ChampDate from '../../components/ChampDate.svelte'

  type Props = { date: string; modifiable: boolean; format: (date: string) => string; onchange: (date: string) => void }
  let props: Props = $props()

  let date = $state(untrack(() => props.date))
  let modifiable = $state(untrack(() => props.modifiable))

  export function maj(d: string, m: boolean) {
    date = d
    modifiable = m
  }
</script>

{#if modifiable}
  <ChampDate type="date" required class="grf-echeance-cdate" value={date} label="Échéance" format={props.format} onchange={(v) => v && props.onchange(v)} />
{:else}
  <span>{props.format(date)}</span>
{/if}
