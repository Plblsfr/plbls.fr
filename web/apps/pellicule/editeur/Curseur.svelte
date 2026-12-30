<script lang="ts">
  let { valeur, min = -100, max = 100, pas = 1, label, unite = '', defaut = 0, onregler, onvalider = () => {} }: {
    valeur: number; min?: number; max?: number; pas?: number; label: string; unite?: string; defaut?: number; onregler: (v: number) => void; onvalider?: () => void
  } = $props()
  const texte = $derived(`${valeur > 0 && min < 0 ? '+' : valeur < 0 ? '−' : ''}${String(Math.abs(valeur)).replace('.', ',')}${unite}`)
</script>

<label class="pel-curseur">
  <span>{label}</span>
  <input type="range" {min} {max} step={pas} value={valeur} aria-valuetext={texte} oninput={(e) => onregler(Number(e.currentTarget.value))} onchange={onvalider} ondblclick={() => { onregler(defaut); onvalider() }} />
  <span class="pel-curseur-valeur" aria-hidden="true">{texte}</span>
</label>
