<script lang="ts">
  import { Alerte, BarreActions, Bouton, confirmer, Icon, pluriel, Segments } from '@plbls/ui-svelte'
  import ChoixGens, { type GensProposes } from './ChoixGens.svelte'
  import BrouillonRepris from '$plbls/components/BrouillonRepris.svelte'
  import { api } from '../lib/api'
  import { curseurAuDepart } from '$plbls/lib/curseur-depart'
  import { Saisie } from '$plbls/lib/saisies.svelte'
  import { router } from '../lib/route.svelte'
  import { app } from '../lib/store.svelte'
  import { untrack } from 'svelte'
  import { notify } from '$plbls/lib/ui'

  const saisie = new Saisie('message-aux-gens', { tous: false, content: '' })
  $effect(() => saisie.garder())
  let botA = $state<string[]>([])
  let botNom = $state<Pick<GensProposes, 'pseudo' | 'nom'>>({ pseudo: '', nom: '' })
  $effect(() => {
    const g = app.gens.find((x) => x.id === router.parametre('a'))
    if (g) untrack(() => { saisie.valeur.tous = false; botA = [g.id]; botNom = { pseudo: g.pseudo, nom: g.name || g.pseudo } })
  })
  let combien = $state<number | null>(null)
  let parti = $state('')
  api.adminStats().then((s) => (combien = s.users), () => {})

  const pret = $derived(!!saisie.valeur.content.trim() && (saisie.valeur.tous || botA.length > 0))
  const tousLesGens = $derived(combien === null ? 'Tout le monde' : `Tout le monde (${combien})`)

  async function envoyer(e: SubmitEvent) {
    e.preventDefault()
    if (!pret) return
    const { tous, content } = saisie.valeur
    const question = tous
      ? { titre: 'Envoyer à tout le monde', message: `Envoyer ce message à ${combien === null ? 'tout le monde' : pluriel(combien, 'personne')} ?`, action: 'Envoyer à tous', destructif: true }
      : { titre: 'Envoyer le message', message: `Envoyer ce message en privé à ${botNom.nom} ?`, action: 'Envoyer' }
    if (!(await confirmer(question))) return
    parti = ''
    try {
      const r = await api.botMessage(content.trim(), tous ? '' : botNom.pseudo)
      parti = `Message envoyé à ${pluriel(r.sent, 'personne')}.`
      saisie.valeur.content = ''
      saisie.enregistree()
    } catch (err) { notify.error(err, 'Le message n’est pas parti. Il est gardé, réessaie.') }
  }
</script>

<section class="v-card adm-card adm-narrow">
  <p class="v-note">Le message part en privé, au nom de l’application. Les gens le lisent sans pouvoir y répondre.</p>
  {#if parti}<Alerte ton="ok">{parti}</Alerte>{/if}
  {#if saisie.repris}<BrouillonRepris onabandonner={() => saisie.abandonner()} />{/if}
  <form class="adm-form" onsubmit={envoyer}>
    <div class="plbls-field">
      <label class="plbls-field__label" for="adm-msg">Message</label>
      <textarea id="adm-msg" class="plbls-input plbls-textarea" rows="4" bind:value={saisie.valeur.content} required maxlength="4000" {@attach curseurAuDepart}></textarea>
    </div>
    <div class="plbls-field">
      <span class="plbls-field__label">Envoyer à</span>
      <Segments label="Envoyer à" bind:valeur={saisie.valeur.tous} options={[{ valeur: false, label: 'Une personne' }, { valeur: true, label: tousLesGens }]} />
      {#if !saisie.valeur.tous}<ChoixGens label="Destinataire" bind:choix={botA} onchoix={(c) => (botNom = c)} />{/if}
    </div>
    <BarreActions message={pret ? 'Tu confirmes avant l’envoi.' : ''} active={false}>
      <Bouton type="submit" disabled={!pret}><Icon name="envoi" size={16} />Envoyer</Bouton>
    </BarreActions>
  </form>
</section>

<style>
  .adm-card { display: flex; flex-direction: column; gap: 12px; min-width: 0; }
  .adm-narrow { max-width: 720px; }
  .adm-card > p { margin: 0; }
  .adm-form { display: flex; flex-direction: column; gap: 12px; }
  textarea { resize: vertical; }
</style>
