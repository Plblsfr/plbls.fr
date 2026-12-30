<script lang="ts">
  import { Alerte, BarreActions, Bouton, ChampDate, EtatVide, Etiquette, Icon, Interrupteur, Segments, confirmer, Attente } from '@plbls/ui-svelte'
  import { completerEntete } from '../../../../socle/lib/entete.svelte'
  import { untrack } from 'svelte'
  import BrouillonRepris from '../../../../socle/components/BrouillonRepris.svelte'
  import { curseurAuDepart } from '../../../../socle/lib/curseur-depart'
  import { router } from '../../../../socle/lib/route.svelte'
  import { lireSaisie, Saisie } from '../../../../socle/lib/saisies.svelte'
  import Accessoire from './Accessoire.svelte'
  import ScenePage from './ScenePage.svelte'
  import { api } from '../../../../apps/estompe/lib/api'
  import { DECORS, MESSAGE_MAX, NOM_MAX, SURTITRE_MAX, THEMES, erreurSaisie, etatDe, propositionDe, surtitreDu, type Decor, type EvenementAdmin, type EvenementSaisie } from '../../../../socle/lib/evenement'
  import { messageOf } from '../../../../socle/lib/ui'
  import { Lecture } from '../../../../socle/lib/lecture.svelte'
  import { evenements } from '../../../../apps/estompe/lib/evenement.svelte'


  const ETATS = { 'en-cours': ['en cours', 'ok'], 'a-venir': ['à venir', 'info'], termine: ['terminé', 'neutre'], inactif: ['désactivé', 'neutre'] } as const

  const lecture = new Lecture(() => api.adminEvenements(), 'Impossible de lire les évènements pour le moment.')
  let edition = $state.raw<{ id: string | null; brouillon: Saisie<EvenementSaisie>; saisie: EvenementSaisie } | null>(null)
  $effect(() => edition?.brouillon.garder())
  let occupe = $state(false)
  let info = $state('')
  let echec = $state('')

  const aujourdhui = $derived(evenements.jour)
  const erreur = $derived(edition ? erreurSaisie(edition.saisie) : '')
  const jourApercu = $derived(edition ? (aujourdhui < edition.saisie.starts_on || aujourdhui > edition.saisie.ends_on ? edition.saisie.starts_on : aujourdhui) : aujourdhui)
  const themeApercu = $derived(edition ? THEMES[edition.saisie.decor] : null)
  const surtitreApercu = $derived(edition ? surtitreDu(new Date(`${jourApercu}T12:00`), { ...edition.saisie, id: '' }) : '')

  const charger = lecture.lire
  void charger()

  const jourLong = (j: string, annee?: 'numeric') => new Date(`${j}T12:00`).toLocaleDateString('fr-FR', { day: 'numeric', month: 'long', year: annee }).replace(/^1 /, '1er ')
  const periode = (e: Pick<EvenementSaisie, 'starts_on' | 'ends_on'>) => `du ${jourLong(e.starts_on, 'numeric')} au ${jourLong(e.ends_on, 'numeric')}`

  const ouverte = $derived(router.parametre('evenement'))
  const chargees = $derived(!!lecture.data)

  const depart = (id: string): EvenementSaisie | null => {
    if (id === 'nouveau') return { decor: 'noel', ...propositionDe('noel', aujourdhui), active: true, subtitle: '', message: '' }
    const e = lecture.data?.find((x) => x.id === id)
    return e ? { decor: e.decor, name: e.name, starts_on: e.starts_on, ends_on: e.ends_on, active: e.active, subtitle: e.subtitle, message: e.message } : null
  }
  $effect(() => {
    const id = ouverte
    if (id !== 'nouveau' && !chargees) return
    edition = untrack(() => {
      const base = id ? depart(id) : null
      if (!base) return null
      const brouillon = new Saisie(`evenement:${id}`, base)
      return { id: id === 'nouveau' ? null : id, brouillon, get saisie() { return brouillon.valeur } }
    })
  })

  const ouvrir = (id: string) => {
    info = ''
    echec = ''
    router.ouvrirFiche('evenement', id)
  }
  const fermer = () => router.fermerFiche('evenement')
  const annuler = () => {
    edition?.brouillon.abandonner()
    fermer()
  }
  const aReprendre = (id: string) => !edition && lireSaisie(`evenement:${id}`) !== null

  function choisirDecor(d: Decor) {
    if (edition && !edition.id) Object.assign(edition.saisie, propositionDe(d, aujourdhui))
  }

  async function enregistrer() {
    if (!edition || erreur || occupe) return
    occupe = true
    echec = ''
    const s = { ...edition.saisie, name: edition.saisie.name.trim(), subtitle: edition.saisie.subtitle.trim(), message: edition.saisie.message.trim() }
    try {
      if (edition.id) await api.updateEvenement(edition.id, s)
      else await api.createEvenement(s)
      info = `« ${s.name} » enregistré${s.active ? ', décor visible ' + periode(s) : ', désactivé'}`
      edition.brouillon.abandonner()
      fermer()
      await charger()
    } catch (e) { echec = messageOf(e, 'L’évènement n’a pas été enregistré. Rien n’est perdu, réessaie.') } finally { occupe = false }
  }

  async function supprimer() {
    if (!edition?.id || occupe) return
    const nom = edition.saisie.name
    if (!(await confirmer({ titre: 'Supprimer l’évènement', message: `Supprimer « ${nom} » ? Son décor disparaît aussitôt de l'interface.`, action: 'Supprimer', destructif: true }))) return
    occupe = true
    echec = ''
    try {
      await api.deleteEvenement(edition.id)
      info = `« ${nom} » supprimé`
      edition.brouillon.abandonner()
      fermer()
      await charger()
    } catch (e) { echec = messageOf(e, 'L’évènement n’a pas été supprimé. Réessaie.') } finally { occupe = false }
  }

  completerEntete(() => (edition ? {} : { action }))
</script>

{#snippet action()}<Bouton onclick={() => ouvrir('nouveau')}><Icon name="plus" size={16} />Créer un évènement</Bouton>{/snippet}

{#if edition}
  <section class="v-card adm-card evt-editeur" aria-labelledby="evt-titre">
    <h2 class="adm-t" id="evt-titre">{edition.id ? 'Modifier l’évènement' : 'Nouvel évènement'}</h2>
    {#if edition.brouillon.repris}<BrouillonRepris onabandonner={() => edition?.brouillon.abandonner()} />{/if}
    <div class="evt-grille">
      <form id="evt-form" class="evt-form" onsubmit={(e) => { e.preventDefault(); void enregistrer() }}>
        <div class="plbls-field">
          <span class="plbls-field__label" aria-hidden="true">Décor</span>
          <Segments label="Décor" mode="radios" bind:valeur={edition.saisie.decor} options={DECORS.map((d) => ({ valeur: d.valeur as Decor, label: d.label }))} onchange={choisirDecor} />
        </div>
        <div class="plbls-field">
          <label class="plbls-field__label" for="evt-nom">Nom</label>
          <input id="evt-nom" class="plbls-input" maxlength={NOM_MAX} required bind:value={edition.saisie.name} {@attach (n: HTMLInputElement) => { curseurAuDepart(n); untrack(() => n.select()) }} />
        </div>
        <div class="evt-dates">
          <div class="plbls-field">
            <span class="plbls-field__label" aria-hidden="true">Début</span>
            <ChampDate label="Début" bind:value={edition.saisie.starts_on} required />
          </div>
          <div class="plbls-field">
            <span class="plbls-field__label" aria-hidden="true">Fin (incluse)</span>
            <ChampDate label="Fin" bind:value={edition.saisie.ends_on} min={edition.saisie.starts_on} required />
          </div>
        </div>
        <Interrupteur bind:checked={edition.saisie.active} aria-describedby="evt-actif-aide">Activer le décor pendant ces dates</Interrupteur>
        <p class="v-note" id="evt-actif-aide">Désactivé, l'évènement reste ici sans rien afficher. Chacun peut aussi l'éteindre pour lui (boule sur la page de connexion, Paramètres › Apparence).</p>
        <div class="plbls-field">
          <label class="plbls-field__label" for="evt-surtitre">Surtitre de la page de connexion</label>
          <input id="evt-surtitre" class="plbls-input" maxlength={SURTITRE_MAX} placeholder="Automatique : Joyeux Noël, Bonne année…" bind:value={edition.saisie.subtitle} />
        </div>
        <div class="plbls-field">
          <label class="plbls-field__label" for="evt-message">Message</label>
          <input id="evt-message" class="plbls-input" maxlength={MESSAGE_MAX} placeholder="Facultatif : phrase sous le titre" bind:value={edition.saisie.message} />
        </div>
        {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
        {#if echec}<div {@attach (n: HTMLElement) => n.scrollIntoView?.({ block: 'center' })}><Alerte ton="danger">{echec}</Alerte></div>{/if}
      </form>
      <aside class="evt-apercu" aria-label="Aperçu">
        <span class="v-eyebrow">Aperçu · page de connexion le {jourLong(jourApercu)}</span>
        <div class="evt-vitrine" style:--c-fond={themeApercu?.ciel.fond} style:--c-encre={themeApercu?.ciel.encre} style:--c-accent={themeApercu?.ciel.accent}>
          {#key edition.saisie.decor}<ScenePage decor={edition.saisie.decor} compact />{/key}
          <span class="evt-logo">plbls<span>.fr</span><Accessoire decor={edition.saisie.decor} /></span>
          <div class="evt-texte">
            {#if surtitreApercu}<p class="evt-surtitre">{surtitreApercu}</p>{/if}
            <p class="evt-titre">Plbls, sur <span>invitation</span> seulement.</p>
            {#if edition.saisie.message.trim()}<p class="evt-message">{edition.saisie.message.trim()}</p>{/if}
          </div>
        </div>
        <span class="v-note">Partout ailleurs (salons, messages privés, Entracte…) : chute légère de {themeApercu?.particules.nom} sur la zone principale et {themeApercu?.accessoire} sur le logo de Plbls.</span>
      </aside>
    </div>
    <BarreActions active={false}>
      {#if edition.id}<Bouton variante="discret" danger disabled={occupe} onclick={supprimer}>Supprimer</Bouton>{/if}
      <Bouton variante="contour" disabled={occupe} onclick={annuler}>Annuler</Bouton>
      <Bouton type="submit" form="evt-form" occupe={occupe} disabled={!!erreur}>Enregistrer</Bouton>
    </BarreActions>
  </section>
{:else}
  <section class="v-card adm-card">
    <p class="v-note">Un évènement actif habille la page de connexion entre ses dates (heure locale de chacun), et fait tomber les particules de son thème (flocons, cœurs, fleurs, feuilles) sur tous les écrans. Hors évènement, aucun décor.</p>
    {#if info}<Alerte ton="ok">{info}</Alerte>{/if}
    {#if aReprendre('nouveau')}
      <Alerte icone={false}>Tu as un évènement commencé et pas enregistré.{#snippet action()}<Bouton variante="lien" compact onclick={() => ouvrir('nouveau')}>Reprendre</Bouton>{/snippet}</Alerte>
    {/if}
    {#if !lecture.data}
      <Attente texte="Lecture des évènements…" erreur={lecture.erreur} reessayer={charger} />
    {:else if !lecture.data.length}
      <EtatVide icone="etoile" texte="Aucun évènement." />
    {:else}
      <ul class="evt-liste">
        {#each lecture.data as e (e.id)}
          {@const [etat, ton] = ETATS[etatDe(e, aujourdhui)]}
          <li>
            <button class="evt-item" onclick={() => ouvrir(e.id)}>
              <span class="evt-item-t"><b>{e.name}</b><span class="v-mute">{DECORS.find((d) => d.valeur === e.decor)?.label ?? e.decor}</span></span>
              <span class="v-note">{periode(e)}</span>
              <span class="evt-tags">{#if aReprendre(e.id)}<Etiquette ton="attention">à reprendre</Etiquette>{/if}<Etiquette {ton}>{etat}</Etiquette></span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{/if}

<style>
  .adm-card { display: flex; flex-direction: column; gap: 12px; min-width: 0; }
  .adm-t { margin: 0; font-family: var(--f-titre); font-size: 20px; font-weight: 700; letter-spacing: -0.02em; }
  .adm-card > p { margin: 0; }
  .evt-liste { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .evt-item { display: grid; grid-template-columns: minmax(0, 1fr) auto; align-items: center; gap: 2px 10px; width: 100%; padding: 10px 4px; border: 0; border-bottom: 1px solid var(--trait); background: none; color: inherit; font: inherit; text-align: left; cursor: pointer; }
  .evt-liste li:last-child .evt-item { border-bottom: 0; }
  .evt-item:hover { background: var(--papier); }
  .evt-item-t { display: flex; align-items: baseline; gap: 8px; min-width: 0; overflow-wrap: anywhere; }
  .evt-item .v-note { grid-column: 1; }
  .evt-tags { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 6px; grid-column: 2; grid-row: 1 / span 2; }
  .evt-form :global(.v-seg) { flex-wrap: wrap; align-self: flex-start; border-radius: var(--r-l); }
  .evt-grille { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 24px; align-items: start; }
  .evt-form { display: flex; flex-direction: column; gap: 14px; min-width: 0; }
  .evt-form > p { margin: -6px 0 0; }
  .evt-dates { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(190px, 100%), 1fr)); gap: 12px; }
  .evt-apercu { position: sticky; top: 0; display: flex; flex-direction: column; gap: 8px; min-width: 0; }
  .evt-vitrine { position: relative; isolation: isolate; overflow: hidden; display: flex; flex-direction: column; justify-content: space-between; gap: 24px; min-height: 280px; padding: 20px; border-radius: var(--r-l); background: var(--c-fond); color: var(--c-encre); box-shadow: var(--o1); }
  .evt-logo, .evt-texte { position: relative; z-index: 1; }
  .evt-logo { align-self: flex-start; font-family: var(--f-titre); font-size: 20px; font-weight: 700; letter-spacing: -0.04em; line-height: 1; }
  .evt-logo > span, .evt-titre span { color: var(--c-accent); }
  .evt-texte { display: flex; flex-direction: column; gap: 6px; margin-bottom: 30%; }
  .evt-texte p { margin: 0; }
  .evt-surtitre { font-family: var(--f-mono); font-size: var(--t-min); opacity: 0.75; }
  .evt-titre { font-family: var(--f-titre); font-size: 24px; font-weight: 700; letter-spacing: -0.04em; line-height: 1; }
  .evt-message { font-size: 14px; opacity: 0.8; overflow-wrap: anywhere; }
  @container adm (max-width: 752px) { .evt-grille { grid-template-columns: minmax(0, 1fr); } .evt-apercu { position: static; } }
</style>
