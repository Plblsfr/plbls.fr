<script lang="ts">
  import { Alerte, Bouton, Interrupteur, Modal, Segments } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import { vigieApi, type Saisie as Champs, type Surveillance } from './api'
  import BrouillonRepris from '$socle/components/BrouillonRepris.svelte'
  import { Saisie } from '$socle/lib/saisies.svelte'

  type Props = { surveillance: Surveillance | null; groupes: string[]; onfermer: () => void; onenregistre: (m: Surveillance) => void }
  let { surveillance, groupes, onfermer, onenregistre }: Props = $props()

  const INTERVALLES = [[30, '30 secondes'], [60, '1 minute'], [120, '2 minutes'], [300, '5 minutes'], [900, '15 minutes'], [3600, '1 heure']] as const
  const VIDE: Champs = { name: '', group: '', kind: 'http', target: '', expected_status: null, expected_text: null, interval_s: 60, timeout_s: 10, public: true, active: true }

  const brouillon = new Saisie<Champs>(untrack(() => `surveillance:${surveillance?.id ?? 'nouvelle'}`), untrack(() => ({ ...(surveillance ?? VIDE) })))
  $effect(() => brouillon.garder())
  const s = $derived(brouillon.valeur)
  const abandonner = () => {
    brouillon.abandonner()
    onfermer()
  }
  let occupe = $state(false)
  let erreur = $state('')

  async function enregistrer(e: SubmitEvent) {
    e.preventDefault()
    occupe = true
    erreur = ''
    try {
      const faite = await (surveillance ? vigieApi.modifier(surveillance.id, s) : vigieApi.creer(s))
      brouillon.abandonner()
      onenregistre(faite)
    } catch (err) {
      erreur = (err as Error).message
    } finally {
      occupe = false
    }
  }
</script>

<Modal title={surveillance ? `Modifier ${surveillance.name}` : 'Nouvelle surveillance'} onclose={onfermer}>
  <form onsubmit={enregistrer}>
    {#if brouillon.repris}<BrouillonRepris onabandonner={() => brouillon.abandonner()} />{/if}
    <Segments label="Type de surveillance" mode="radios" options={[{ valeur: 'http', label: 'Site' }, { valeur: 'tcp', label: 'Port à surveiller' }]} bind:valeur={s.kind} />
    <div class="plbls-field">
      <label class="plbls-field__label" for="vigie-nom">Nom</label>
      <input class="plbls-input" id="vigie-nom" required maxlength="80" autocomplete="off" bind:value={s.name} />
    </div>
    <div class="plbls-field">
      <label class="plbls-field__label" for="vigie-cible">{s.kind === 'http' ? 'Adresse' : 'Adresse et port'}</label>
      {#if s.kind === 'http'}
        <input class="plbls-input" id="vigie-cible" type="url" pattern="https?://.+" title="Adresse en http:// ou https://" required placeholder="https://exemple.fr" bind:value={s.target} />
      {:else}
        <input class="plbls-input" id="vigie-cible" pattern=".+:[0-9]+" title="adresse:port" required placeholder="voix.exemple.fr:7881" autocapitalize="off" spellcheck="false" bind:value={s.target} />
      {/if}
    </div>
    <div class="plbls-field">
      <label class="plbls-field__label" for="vigie-groupe">Groupe (facultatif)</label>
      <input class="plbls-input" id="vigie-groupe" maxlength="80" autocomplete="off" list="vigie-groupes" bind:value={s.group} />
      <datalist id="vigie-groupes">{#each groupes as g (g)}<option value={g}></option>{/each}</datalist>
    </div>
    <div class="deux">
      <div class="plbls-field">
        <label class="plbls-field__label" for="vigie-intervalle">Vérifier toutes les</label>
        <select class="plbls-select" id="vigie-intervalle" bind:value={s.interval_s}>{#each INTERVALLES as [v, l] (v)}<option value={v}>{l}</option>{/each}</select>
      </div>
      <div class="plbls-field">
        <label class="plbls-field__label" for="vigie-delai">Délai maximal (secondes)</label>
        <input class="plbls-input" id="vigie-delai" type="number" min="1" max="30" required bind:value={s.timeout_s} />
      </div>
    </div>
    {#if s.kind === 'http'}
      <div class="deux">
        <div class="plbls-field">
          <label class="plbls-field__label" for="vigie-code">Réponse attendue</label>
          <input class="plbls-input" id="vigie-code" type="number" min="100" max="599" placeholder="200" bind:value={s.expected_status} />
        </div>
        <div class="plbls-field">
          <label class="plbls-field__label" for="vigie-texte">Texte attendu dans la page</label>
          <input class="plbls-input" id="vigie-texte" maxlength="200" autocomplete="off" bind:value={s.expected_text} />
        </div>
      </div>
    {/if}
    <Interrupteur bind:checked={s.public}>Visible sur la page d’état publique</Interrupteur>
    {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
    <div class="v-actions">
      <Bouton variante="discret" onclick={abandonner}>Annuler</Bouton>
      <Bouton type="submit" {occupe}>{surveillance ? 'Enregistrer' : 'Ajouter'}</Bouton>
    </div>
  </form>
</Modal>

<style>
  form { display: grid; gap: 16px; }
  form > :global(.v-seg) { justify-self: start; }
  .deux { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; align-items: end; }
  @media (max-width: 480px) { .deux { grid-template-columns: 1fr; } }
</style>
