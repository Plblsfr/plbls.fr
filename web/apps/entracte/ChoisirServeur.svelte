<script lang="ts">
  import { Alerte, Bouton, Icon } from '@plbls/ui-svelte'
  import Entete from '../../socle/components/Entete.svelte'
  import { duCompte, lireServeur, oublierServeur, retenirServeur, trouverServeur, type Serveur } from '../../socle/lecture/serveur'
  import { serviceInscrit } from '../../socle/registre'
  import { platform } from '../../socle/lib/platform'
  import { entracte } from './entracte.svelte'

  const serveur = lireServeur()
  const DemandeAcces = serviceInscrit('films')?.autonome?.DemandeAcces
  let adresse = $state('')
  let erreur = $state('')
  let occupe = $state(false)

  const TITRES = { session: 'Connecte-toi à ton serveur', refus: 'Ton compte n’a pas accès à ce serveur', panne: 'Ton serveur ne répond pas' }
  const etat = $derived(serveur && entracte.etat !== 'ouvert' ? entracte.etat : 'vide')

  async function tenter(suite: () => Promise<void>) {
    occupe = true
    erreur = ''
    try { await suite() } catch (e) { erreur = e instanceof Error && e.message ? e.message : 'La connexion à ce serveur a échoué.' } finally { occupe = false }
  }

  async function connecter(s: Serveur) {
    if (!duCompte(s.url)) await platform.lecteur!.connecter(s.issuer)
    location.reload()
  }

  const choisir = () => tenter(async () => {
    const s = await trouverServeur(adresse)
    retenirServeur(s)
    try { await connecter(s) } catch (e) { oublierServeur(); throw e }
  })

  const reessayer = () => tenter(async () => {
    await entracte.interroger().catch(() => {})
    await entracte.start()
  })

  const changer = () => tenter(() => entracte.quitterServeur())
</script>

<svelte:window ononline={() => { if (etat === 'panne' && !occupe) void reessayer() }} />
<Entete titre="Entracte" />
<div class="acces acces-page">
  {#if etat === 'attente'}
    <div class="acces-attente" role="status"><span class="loader-text">Connexion à ton serveur…</span></div>
  {:else}
    <div class="acces-carte">
      <span class="acces-pastille" aria-hidden="true"><Icon name="entracte" size={22} /></span>
      {#if serveur && etat !== 'vide'}
        <h2>{TITRES[etat]}</h2>
        <p class="acces-texte adresse">{serveur.url}</p>
        {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
        {#if etat === 'refus' && DemandeAcces && duCompte(serveur.url)}<DemandeAcces service="films" onouvert={reessayer} />
        {:else if etat === 'panne' || duCompte(serveur.url)}<Bouton bloc {occupe} onclick={reessayer}>Réessayer</Bouton>
        {:else}<Bouton bloc {occupe} onclick={() => tenter(() => connecter(serveur))}>Se connecter</Bouton>{/if}
        <Bouton variante="lien" class="acces-second" disabled={occupe} onclick={changer}>Changer de serveur</Bouton>
      {:else}
        <h2>Choisis ton serveur</h2>
        <p class="acces-texte">Entracte est un lecteur. Il est livré sans aucun film : il lit ceux de ton serveur Entracte.</p>
        <form onsubmit={(e) => { e.preventDefault(); void choisir() }}>
          <label class="plbls-field"><span>Adresse du serveur</span>
            <input class="plbls-input" type="text" inputmode="url" autocapitalize="none" autocomplete="off" spellcheck="false" maxlength="300" required placeholder="https://" bind:value={adresse} />
          </label>
          {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
          <Bouton type="submit" bloc {occupe}>Se connecter</Bouton>
        </form>
      {/if}
    </div>
  {/if}
</div>

<style>
  form { display: flex; flex-direction: column; gap: var(--espace-4); }
  .adresse { overflow-wrap: anywhere; }
</style>
