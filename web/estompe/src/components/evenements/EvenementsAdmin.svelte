<script lang="ts">
  import { Alerte, Bouton, ChampDate, EtatVide, Etiquette, Icon, Interrupteur, Segments, confirmer } from '@plbls/ui-svelte'
  import SceneNoel from './SceneNoel.svelte'
  import { api } from '../../lib/api'
  import { DECORS, MESSAGE_MAX, NOM_MAX, SURTITRE_MAX, erreurSaisie, etatDe, jourLocal, surtitreDu, type Decor, type EvenementAdmin, type EvenementSaisie } from '../../lib/evenement'
  import { evenements } from '../../lib/evenement.svelte'

  let { fail }: { fail: (e: unknown) => void } = $props()

  const ETATS = { 'en-cours': ['en cours', 'ok'], 'a-venir': ['à venir', 'info'], termine: ['terminé', 'neutre'], inactif: ['désactivé', 'neutre'] } as const

  let liste = $state<EvenementAdmin[]>([])
  let chargee = $state(false)
  let edition = $state<{ id: string | null; saisie: EvenementSaisie } | null>(null)
  let occupe = $state(false)
  let info = $state('')

  const aujourdhui = $derived(evenements.jour)
  const erreur = $derived(edition ? erreurSaisie(edition.saisie) : '')
  const jourApercu = $derived(edition ? (aujourdhui < edition.saisie.starts_on || aujourdhui > edition.saisie.ends_on ? edition.saisie.starts_on : aujourdhui) : aujourdhui)
  const surtitreApercu = $derived(edition ? surtitreDu(new Date(`${jourApercu}T12:00`), { ...edition.saisie, id: '' }) : '')

  const charger = () => api.adminEvenements().then((l) => { liste = l; chargee = true }).catch(fail)
  void charger()

  const periode = (e: Pick<EvenementSaisie, 'starts_on' | 'ends_on'>) => {
    const f = (j: string) => new Date(`${j}T12:00`).toLocaleDateString('fr-FR', { day: 'numeric', month: 'long', year: 'numeric' })
    return `du ${f(e.starts_on)} au ${f(e.ends_on)}`
  }

  function nouveau() {
    const a = Number(aujourdhui.slice(0, 4)) + (aujourdhui.slice(5) > '12-25' ? 1 : 0)
    info = ''
    edition = { id: null, saisie: { decor: 'noel', name: `Noël ${a}`, starts_on: `${a}-12-01`, ends_on: `${a + 1}-01-06`, active: true, subtitle: '', message: '' } }
  }

  function modifier(e: EvenementAdmin) {
    info = ''
    edition = { id: e.id, saisie: { decor: e.decor, name: e.name, starts_on: e.starts_on, ends_on: e.ends_on, active: e.active, subtitle: e.subtitle, message: e.message } }
  }

  async function enregistrer() {
    if (!edition || erreur || occupe) return
    occupe = true
    const s = { ...edition.saisie, name: edition.saisie.name.trim(), subtitle: edition.saisie.subtitle.trim(), message: edition.saisie.message.trim() }
    try {
      if (edition.id) await api.updateEvenement(edition.id, s)
      else await api.createEvenement(s)
      info = `« ${s.name} » enregistré${s.active ? ', décor visible ' + periode(s) : ', désactivé'}`
      edition = null
      await charger()
    } catch (e) { fail(e) } finally { occupe = false }
  }

  async function supprimer() {
    if (!edition?.id || occupe) return
    const nom = edition.saisie.name
    if (!(await confirmer({ titre: 'Supprimer l’évènement', message: `Supprimer « ${nom} » ? Son décor disparaît aussitôt de l'interface.`, action: 'Supprimer', destructif: true }))) return
    occupe = true
    try {
      await api.deleteEvenement(edition.id)
      info = `« ${nom} » supprimé`
      edition = null
      await charger()
    } catch (e) { fail(e) } finally { occupe = false }
  }
</script>

{#if edition}
  <section class="v-card adm-card evt-editeur" aria-labelledby="evt-titre">
    <h2 class="adm-t" id="evt-titre">{edition.id ? 'Modifier l’évènement' : 'Nouvel évènement'}</h2>
    <div class="evt-grille">
      <form class="evt-form" onsubmit={(e) => { e.preventDefault(); void enregistrer() }}>
        <div class="plbls-field">
          <span class="plbls-field__label" aria-hidden="true">Décor</span>
          <Segments label="Décor" mode="radios" bind:valeur={edition.saisie.decor} options={DECORS.map((d) => ({ valeur: d.valeur as Decor, label: d.label }))} />
        </div>
        <div class="plbls-field">
          <label class="plbls-field__label" for="evt-nom">Nom</label>
          <input id="evt-nom" class="plbls-input" maxlength={NOM_MAX} required bind:value={edition.saisie.name} />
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
        <p class="v-note" id="evt-actif-aide">Désactivé, l'évènement reste ici sans rien afficher. Chacun peut aussi éteindre le décor pour lui (boule sur la page de connexion, Paramètres › Apparence).</p>
        <div class="plbls-field">
          <label class="plbls-field__label" for="evt-surtitre">Surtitre de la page de connexion</label>
          <input id="evt-surtitre" class="plbls-input" maxlength={SURTITRE_MAX} placeholder="Automatique : compte à rebours, Joyeux Noël, Bonne année…" bind:value={edition.saisie.subtitle} />
        </div>
        <div class="plbls-field">
          <label class="plbls-field__label" for="evt-message">Message</label>
          <input id="evt-message" class="plbls-input" maxlength={MESSAGE_MAX} placeholder="Facultatif : remplace la phrase sous le titre" bind:value={edition.saisie.message} />
        </div>
        {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
        <div class="evt-actions">
          {#if edition.id}<Bouton variante="discret" danger disabled={occupe} onclick={supprimer}>Supprimer</Bouton>{/if}
          <span class="grow"></span>
          <Bouton variante="contour" disabled={occupe} onclick={() => (edition = null)}>Annuler</Bouton>
          <Bouton type="submit" occupe={occupe} disabled={!!erreur}>Enregistrer</Bouton>
        </div>
      </form>
      <aside class="evt-apercu" aria-label="Aperçu">
        <span class="v-eyebrow">Aperçu · page de connexion le {new Date(`${jourApercu}T12:00`).toLocaleDateString('fr-FR', { day: 'numeric', month: 'long' })}</span>
        <div class="evt-vitrine" data-decor={edition.saisie.decor}>
          {#if edition.saisie.decor === 'noel'}<SceneNoel flocons={18} />{/if}
          <span class="evt-logo">plbls<span>.fr</span></span>
          <div class="evt-texte">
            {#if surtitreApercu}<p class="evt-surtitre">{surtitreApercu}</p>{/if}
            <p class="evt-titre">Un coin du web {edition.saisie.decor === 'noel' ? 'illuminé' : 'tenu'} entre <span>amis</span>.</p>
            <p class="evt-message">{edition.saisie.message.trim() || 'Messages, vocal, films et musique, à quelques-uns.'}</p>
          </div>
        </div>
        <span class="v-note">Partout ailleurs (salons, messages privés, Entracte, Sillon…), le décor reste discret : bonnet sur le logo, guirlande en haut de l'écran, neige au pied des panneaux, flocon dans les listes vides.</span>
      </aside>
    </div>
  </section>
{:else}
  <section class="v-card adm-card">
    <div class="evt-h">
      <h2 class="adm-t grow">Évènements</h2>
      <Bouton compact onclick={nouveau}><Icon name="plus" size={16} />Nouvel évènement</Bouton>
    </div>
    <p class="v-note">Un évènement actif habille l'interface de tous, page de connexion comprise, entre ses dates (heure locale de chacun). Hors évènement, aucun décor.</p>
    {#if info}<Alerte ton="ok">{info}</Alerte>{/if}
    {#if chargee && !liste.length}
      <EtatVide icone="etoile" texte="Aucun évènement." />
    {:else}
      <ul class="evt-liste">
        {#each liste as e (e.id)}
          {@const [etat, ton] = ETATS[etatDe(e, aujourdhui)]}
          <li>
            <button class="evt-item" onclick={() => modifier(e)}>
              <span class="evt-item-t"><b>{e.name}</b><span class="v-mute">{DECORS.find((d) => d.valeur === e.decor)?.label ?? e.decor}</span></span>
              <span class="v-note">{periode(e)}</span>
              <Etiquette {ton}>{etat}</Etiquette>
            </button>
          </li>
        {:else}<li class="v-note">Chargement…</li>{/each}
      </ul>
    {/if}
  </section>
{/if}

<style>
  .adm-card { display: flex; flex-direction: column; gap: 12px; min-width: 0; }
  .adm-t { margin: 0; font-family: var(--f-titre); font-size: 20px; font-weight: 700; letter-spacing: -0.02em; }
  .evt-h { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .adm-card > p { margin: 0; }
  .evt-liste { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .evt-item { display: grid; grid-template-columns: minmax(0, 1fr) auto; align-items: center; gap: 2px 10px; width: 100%; padding: 10px 4px; border: 0; border-bottom: 1px solid var(--trait); background: none; color: inherit; font: inherit; text-align: left; cursor: pointer; }
  .evt-liste li:last-child .evt-item { border-bottom: 0; }
  .evt-item:hover { background: var(--papier); }
  .evt-item-t { display: flex; align-items: baseline; gap: 8px; min-width: 0; overflow-wrap: anywhere; }
  .evt-item .v-note { grid-column: 1; }
  .evt-item :global(.v-tag) { grid-column: 2; grid-row: 1 / span 2; }
  .evt-grille { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 24px; align-items: start; }
  .evt-form { display: flex; flex-direction: column; gap: 14px; min-width: 0; }
  .evt-form > p { margin: -6px 0 0; }
  .evt-dates { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; }
  .evt-actions { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .evt-apercu { position: sticky; top: 0; display: flex; flex-direction: column; gap: 8px; min-width: 0; }
  .evt-vitrine { position: relative; isolation: isolate; overflow: hidden; display: flex; flex-direction: column; justify-content: space-between; gap: 24px; min-height: 280px; padding: 20px; border-radius: var(--r-l); background: var(--papier-2); box-shadow: var(--o1); }
  .evt-vitrine[data-decor='noel'] { background: linear-gradient(180deg, #0b1124 0%, #111a35 50%, #18244a 100%); color: #e9edf5; }
  .evt-logo, .evt-texte { position: relative; z-index: 1; }
  .evt-logo { align-self: flex-start; font-family: var(--f-titre); font-size: 20px; font-weight: 700; letter-spacing: -0.04em; line-height: 1; }
  .evt-logo > span, .evt-titre span { color: #f39abb; }
  .evt-vitrine:not([data-decor='noel']) .evt-logo > span, .evt-vitrine:not([data-decor='noel']) .evt-titre span { color: #a3304f; }
  .evt-vitrine[data-decor='noel'] .evt-logo::after { content: ''; position: absolute; top: -12px; left: -8px; width: 22px; aspect-ratio: 40 / 32; background: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 40 32'%3E%3Cpath d='M6 24C8 10 18 2 30 6c4 2 5 8 4 12L26 12C22 16 18 22 18 24Z' fill='%23d6283b'/%3E%3Crect x='3' y='22' width='22' height='7' rx='3.5' fill='%23f4f6fb'/%3E%3Ccircle cx='34' cy='20' r='4' fill='%23f4f6fb'/%3E%3C/svg%3E") center / contain no-repeat; transform: rotate(-14deg); }
  .evt-texte { display: flex; flex-direction: column; gap: 6px; margin-bottom: 30%; }
  .evt-texte p { margin: 0; }
  .evt-surtitre { font-family: var(--f-mono); font-size: 11.5px; opacity: 0.75; }
  .evt-titre { font-family: var(--f-titre); font-size: 24px; font-weight: 700; letter-spacing: -0.04em; line-height: 1; }
  .evt-message { font-size: 13px; opacity: 0.8; overflow-wrap: anywhere; }
  @media (max-width: 960px) { .evt-grille { grid-template-columns: minmax(0, 1fr); } .evt-apercu { position: static; } }
  @media (max-width: 520px) { .evt-dates { grid-template-columns: minmax(0, 1fr); } }
</style>
