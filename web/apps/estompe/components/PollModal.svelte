<script lang="ts">
  import { Icon, ChampDate, Modal, BoutonIcone, Bouton, Interrupteur } from '@plbls/ui-svelte'
  import { app } from '../lib/store.svelte'
  import { cleSondage, noterBrouillon, relireBrouillon } from '../lib/drafts.svelte'
  import { notify } from '../../../socle/lib/ui'

  let { convKey, onclose }: { convKey: string; onclose: () => void } = $props()

  // svelte-ignore state_referenced_locally
  const cle = cleSondage(convKey)
  type Sondage = { question: string; options: string[]; multiple: boolean; hours: number; custom: string }
  const garde = relireBrouillon<Sondage>(cle)

  const DURATIONS = [['1 h', 1], ['24 h', 24], ['3 jours', 72], ['1 semaine', 168], ['Sans clôture', 0], ['Personnalisée', -1]] as const
  let question = $state(garde?.question ?? '')
  let options = $state(garde?.options ?? ['', ''])
  let multiple = $state(garde?.multiple ?? false)
  let hours = $state(garde?.hours ?? 24)
  let custom = $state(garde?.custom ?? '')
  let sending = $state(false)
  let fini = false

  $effect(() => {
    const rempli = question.trim() || options.some((o) => o.trim())
    const sondage = { question, options, multiple, hours, custom }
    if (!fini) noterBrouillon(cle, rempli ? sondage : null)
  })

  function finir() {
    fini = true
    noterBrouillon(cle, null)
    onclose()
  }

  const ok = $derived(!sending && question.trim().length > 0 && options.filter((o) => o.trim()).length >= 2 && (hours >= 0 || (!!custom && new Date(custom) > new Date())))

  async function submit() {
    if (!ok) return
    sending = true
    try {
      const end = hours > 0 ? new Date(Date.now() + hours * 3600e3) : hours < 0 ? new Date(custom) : undefined
      await app.send(convKey, question.trim(), [], undefined, { options: options.map((o) => o.trim()).filter(Boolean), multiple, ...(end ? { closes_at: end.toISOString() } : {}) })
      finir()
    } catch (e) {
      notify.error(e, "Le sondage n'a pas pu être publié")
    } finally {
      sending = false
    }
  }
</script>

<Modal title="Nouveau sondage" {onclose}>
  <form class="poll-form" onsubmit={(e) => { e.preventDefault(); void submit() }}>
    <div class="plbls-field">
      <label class="plbls-field__label" for="poll-question">Question</label>
      <input id="poll-question" class="plbls-input" bind:value={question} maxlength="500" placeholder="Ta question" />
    </div>
    <div class="poll-form-choices">
      <span class="v-lbl">Choix</span>
      {#each options as _, i}
        <div class="poll-form-choice">
          <span class="poll-form-n" aria-hidden="true">{i + 1}</span>
          <input class="plbls-input grow" bind:value={options[i]} maxlength="100" placeholder="Choix {i + 1}" aria-label="Choix {i + 1}" />
          {#if options.length > 2}<BoutonIcone icone="x" label="Supprimer le choix {i + 1}" taille="sm" onclick={() => options.splice(i, 1)} />{/if}
        </div>
      {/each}
      {#if options.length < 10}<button type="button" class="v-btn sm ghost poll-form-add" onclick={() => options.push('')}><Icon name="plus" size={15} />Ajouter un choix</button>{/if}
    </div>
    <Interrupteur bind:checked={multiple}>Autoriser plusieurs réponses</Interrupteur>
    <div class="poll-form-choices">
      <span class="v-lbl" id="poll-cloture">Clôture</span>
      <div class="poll-durations" role="radiogroup" aria-labelledby="poll-cloture">
        {#each DURATIONS as [label, h]}
          <button type="button" class="v-chip" class:on={hours === h} class:line={h < 0 && hours !== h} role="radio" aria-checked={hours === h} onclick={() => (hours = h)}>{label}</button>
        {/each}
      </div>
    </div>
    {#if hours < 0}<ChampDate type="datetime-local" bind:value={custom} label="Date de clôture" />{/if}
    <div class="v-actions">
      <Bouton variante="contour" onclick={finir}>Annuler</Bouton>
      <Bouton type="submit" disabled={!ok}>Publier le sondage</Bouton>
    </div>
  </form>
</Modal>
