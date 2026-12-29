<script lang="ts">
  let { choix, large = false, basculer }: { choix: { nom: string; coche: boolean; fige?: string }[]; large?: boolean; basculer: (nom: string, coche: boolean) => void } = $props()
</script>

<div class="vr-choix" class:large>
  {#each choix as c (c.nom)}
    <label class="plbls-checkbox" title={c.fige}>
      <input class="plbls-checkbox__input" type="checkbox" checked={c.coche} disabled={!!c.fige} onchange={(e) => basculer(c.nom, e.currentTarget.checked)}>
      <span class="plbls-checkbox__case" aria-hidden="true"></span>
      <span class="plbls-checkbox__texte">{c.nom}</span>
    </label>
  {/each}
</div>
