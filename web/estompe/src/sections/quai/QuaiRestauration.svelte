<script lang="ts">
  import { untrack } from 'svelte'
  import Modal from '../../components/Modal.svelte'
  import { notify } from '../../lib/ui'
  import { copieParDefaut, dateHeure, demandeRestauration, modesRestauration, nomGenreElement, quaiApi, taille, type Instantane, type Restauration } from './quai'

  let { instantane, onclose, onlance }: { instantane: Instantane; onclose: () => void; onlance: (r: Restauration) => void } = $props()

  let etape = $state<1 | 2>(1)
  let element = $state(untrack(() => (instantane.elements.length === 1 ? instantane.elements[0].name : '')))
  let mode = $state<'original' | 'copy'>('copy')
  let copie = $state('')
  let saisie = $state('')
  let busy = $state(false)

  const choisi = $derived(instantane.elements.find((e) => e.name === element))
  const modes = $derived(choisi ? modesRestauration(choisi.kind) : [])
  const demande = $derived(demandeRestauration(element, mode, copie, saisie))

  $effect(() => { if (modes.length && !modes.includes(mode)) mode = modes[0] })

  function effet(): string {
    if (!choisi) return ''
    if (choisi.kind === 'etat') return `La base de Quai de l’instantané est reconstituée dans un fichier à part (QUAI_BACKUP_DIR/restaurations/<id>/quai.db). Rien n’est remplacé : la bascule se fait à la main, Quai arrêté (procédure dans la documentation de Quai).`
    if (mode === 'copy') return choisi.kind === 'postgres' ? `Une base neuve « ${copie.trim() || copieParDefaut(choisi.name, choisi.kind)} » est créée et remplie ; la base ${choisi.name} n’est pas touchée.` : `Un volume neuf « ${copie.trim() || copieParDefaut(choisi.name, choisi.kind)} » est créé et rempli ; le volume ${choisi.name} n’est pas touché.`
    return choisi.kind === 'postgres' ? `La base ${choisi.name} est écrasée par celle de l’instantané (pg_restore --clean --if-exists). Les données écrites depuis le ${dateHeure(instantane.date)} sont perdues.` : `Les services Quai qui montent ${choisi.name} sont arrêtés, le volume est vidé puis rempli depuis l’instantané, et les services redémarrés. Les données écrites depuis le ${dateHeure(instantane.date)} sont perdues.`
  }

  async function restaurer() {
    if (!demande) return
    busy = true
    try {
      const { restore } = await quaiApi.restaurer(instantane.id, demande)
      notify.ok(`Restauration de ${restore.element} lancée vers ${restore.destination}.`)
      onlance(restore)
    } catch (e) { notify.error(e, 'La restauration n’a pas pu être lancée') } finally { busy = false }
  }
</script>

<Modal title="Restaurer depuis {instantane.target}" wide {onclose}>
  <div class="qa-resto">
    <p class="v-note">Instantané <span class="v-mono">{instantane.id}</span> du {dateHeure(instantane.date)} · étape {etape} sur 2</p>
    {#if etape === 1}
      <fieldset class="qa-resto-groupe">
        <legend>Élément à restaurer</legend>
        {#each instantane.elements as el (el.name)}
          <label class="qa-resto-choix">
            <input type="radio" name="qa-resto-element" value={el.name} bind:group={element} />
            <span class="v-mono grow">{el.name}</span>
            <span class="qa-petit">{nomGenreElement(el.kind)} · {taille(el.size)}</span>
          </label>
        {/each}
      </fieldset>
      {#if choisi}
        <fieldset class="qa-resto-groupe">
          <legend>Vers</legend>
          {#if modes.includes('original')}
            <label class="qa-resto-choix"><input type="radio" name="qa-resto-mode" value="original" bind:group={mode} /><span class="grow">L’original ({choisi.kind === 'postgres' ? 'base' : 'volume'} {choisi.name}, écrasé)</span></label>
          {/if}
          <label class="qa-resto-choix"><input type="radio" name="qa-resto-mode" value="copy" bind:group={mode} /><span class="grow">{choisi.kind === 'etat' ? 'Un fichier à part (seul choix pour l’état)' : `Une copie (${choisi.kind === 'postgres' ? 'base neuve' : 'volume neuf'}, l’original n’est pas touché)`}</span></label>
        </fieldset>
        {#if mode === 'copy' && choisi.kind !== 'etat'}
          <div class="plbls-field plbls-field--large">
            <label class="plbls-field__label" for="qa-resto-copie">Nom de la copie (facultatif)</label>
            <input id="qa-resto-copie" class="plbls-input v-mono" bind:value={copie} placeholder={copieParDefaut(choisi.name, choisi.kind)} autocomplete="off" spellcheck="false" />
          </div>
        {/if}
        <p class="v-note">{effet()}</p>
      {/if}
      <div class="qa-resto-actions">
        <button class="plbls-button plbls-button--contour" onclick={onclose}>Annuler</button>
        <button class="plbls-button" disabled={!choisi} onclick={() => { saisie = ''; etape = 2 }}>Continuer</button>
      </div>
    {:else if choisi}
      <div class="plbls-alert {mode === 'original' ? 'plbls-alert--erreur' : ''}" role="status"><p class="plbls-alert__corps">{effet()}</p></div>
      <div class="plbls-field plbls-field--large">
        <label class="plbls-field__label" for="qa-resto-nom">Tapez « {choisi.name} » pour confirmer</label>
        <input id="qa-resto-nom" class="plbls-input v-mono" bind:value={saisie} autocomplete="off" spellcheck="false" />
      </div>
      <div class="qa-resto-actions">
        <button class="plbls-button plbls-button--contour" onclick={() => (etape = 1)}>Retour</button>
        <button class="plbls-button {mode === 'original' ? 'plbls-button--danger' : ''}" disabled={busy || !demande} onclick={() => void restaurer()}>{mode === 'original' ? `Écraser ${choisi.name}` : `Restaurer ${choisi.name}`}</button>
      </div>
    {/if}
  </div>
</Modal>

<style>
  .qa-resto { display: flex; flex-direction: column; gap: var(--espace-4); }
  .qa-resto p { margin: 0; }
  .qa-resto-groupe { margin: 0; padding: 0; border: 0; display: flex; flex-direction: column; gap: 2px; }
  .qa-resto-groupe legend { margin-bottom: 6px; padding: 0; font-weight: 600; font-size: 14px; }
  .qa-resto-choix { display: flex; flex-wrap: wrap; gap: var(--espace-3); align-items: center; min-height: 44px; padding: 0 12px; border-radius: var(--r-s); font-size: 14px; cursor: pointer; }
  .qa-resto-choix:hover { background: var(--papier-2); }
  .qa-resto-choix:has(input:checked) { background: var(--rose-doux); }
  .qa-resto-choix span { overflow-wrap: anywhere; }
  .qa-resto-actions { display: flex; flex-wrap: wrap; gap: var(--espace-2); justify-content: flex-end; }
</style>
