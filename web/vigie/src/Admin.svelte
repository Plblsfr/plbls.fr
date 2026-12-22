<script lang="ts">
  import { Alerte, Bouton, BoutonIcone, confirmer, EtatVide, Etiquette, Squelette } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { toast } from '../../../packages/ui/src/js/index.js'
  import Etat from './Etat.svelte'
  import Formulaire from './Formulaire.svelte'
  import { api, depuis, ErreurApi, type Moi, parGroupe, type Surveillance } from './lib'

  let acces = $state<'attente' | 'connexion' | 'refus' | 'ok' | 'erreur'>('attente')
  let moi = $state.raw<Moi | null>(null)
  let gateway = $state('')
  let liste = $state.raw<Surveillance[] | null>(null)
  let erreur = $state('')
  let edition = $state.raw<Surveillance | 'nouvelle' | null>(null)
  let occupee = $state<number | null>(null)

  async function ouvrir() {
    acces = 'attente'
    try {
      gateway = (await api<{ gateway_url: string }>('/config')).gateway_url
      moi = await api<Moi>('/me')
      acces = moi.permissions.admin ? 'ok' : 'refus'
      if (acces === 'ok') await charger()
    } catch (e) {
      acces = e instanceof ErreurApi && e.statut === 401 ? 'connexion' : 'erreur'
      erreur = (e as Error).message
    }
  }

  async function charger() {
    try {
      liste = await api<Surveillance[]>('/monitors')
      erreur = ''
    } catch (e) {
      if (e instanceof ErreurApi && e.statut === 401) acces = 'connexion'
      erreur = (e as Error).message
    }
  }

  onMount(() => {
    ouvrir()
    const t = setInterval(() => { if (acces === 'ok' && !document.hidden) charger() }, 10_000)
    return () => clearInterval(t)
  })

  async function agir(m: Surveillance, action: () => Promise<unknown>, succes: string) {
    occupee = m.id
    try {
      await action()
      toast.success(succes)
      await charger()
    } catch (e) {
      toast.error((e as Error).message)
    } finally {
      occupee = null
    }
  }

  const basculer = (m: Surveillance) => agir(m, () => api(`/monitors/${m.id}`, 'PUT', { ...m, active: !m.active }), m.active ? `${m.name} en pause` : `${m.name} de nouveau surveillé`)

  async function supprimer(m: Surveillance) {
    if (await confirmer({ titre: `Supprimer « ${m.name} » ?`, message: 'Son historique et ses incidents seront effacés aussi.', action: 'Supprimer', destructif: true })) {
      await agir(m, () => api(`/monitors/${m.id}`, 'DELETE'), `${m.name} supprimé`)
    }
  }

  function enregistree(m: Surveillance) {
    toast.success(`${m.name} enregistré`)
    edition = null
    charger()
  }
</script>

{#snippet deconnexion()}
  <form method="post" action="{gateway}/auth/logout?redirect={encodeURIComponent(location.origin)}"><Bouton type="submit" variante="lien">Se déconnecter</Bouton></form>
{/snippet}

{#if acces === 'attente'}
  <div class="bloc"><Squelette forme="bloc" nombre={3} hauteur="72px" label="Chargement de l’administration" /></div>
{:else if acces === 'connexion'}
  <div class="bloc">
    <EtatVide icone="cadenas" titre="Connexion requise" texte="Les surveillances se gèrent avec un compte plbls.fr autorisé.">
      {#snippet action()}<a class="plbls-button" href="{gateway}/auth/login?redirect={encodeURIComponent(location.href)}">Se connecter</a>{/snippet}
    </EtatVide>
  </div>
{:else if acces === 'refus'}
  <div class="bloc">
    <EtatVide icone="cadenas" titre="Accès refusé" texte="{moi?.name} n’a pas la permission « Administrer Vigie », ou le service de droits ne répond pas.">
      {#snippet action()}{@render deconnexion()}{/snippet}
    </EtatVide>
  </div>
{:else if acces === 'erreur'}
  <div class="bloc">
    <Alerte ton="danger" titre="Administration indisponible">
      {erreur}
      {#snippet action()}<Bouton variante="contour" compact onclick={ouvrir}>Réessayer</Bouton>{/snippet}
    </Alerte>
  </div>
{:else}
  <div class="titre">
    <h1>Surveillances</h1>
    <Bouton icone="plus" onclick={() => (edition = 'nouvelle')}>Ajouter</Bouton>
  </div>
  {#if erreur}<div class="bloc"><Alerte ton="danger">{erreur}</Alerte></div>{/if}
  {#if liste && !liste.length}
    <div class="bloc"><EtatVide icone="cible" titre="Aucune surveillance" texte="Ajoutez un site ou un port : il sera vérifié aussitôt." /></div>
  {/if}
  {#each parGroupe(liste ?? []) as g (g.nom)}
    <section>
      {#if g.nom}<h2>{g.nom}</h2>{/if}
      <ul class="lignes v-card">
        {#each g.liste as m (m.id)}
          <li>
            <div class="infos">
              <p class="nom"><b>{m.name}</b><Etat etat={m.state} />{#if !m.public}<Etiquette icone="cadenas">Privée</Etiquette>{/if}</p>
              <p class="cible v-mono">{m.target}</p>
              {#if m.error}<p class="erreur">{m.error}</p>{/if}
              <p class="suivi">
                {#if m.checked_at}Vérifiée il y a {depuis(m.checked_at)}{#if m.latency_ms !== null}{' '}en {m.latency_ms} ms{/if}{:else}Jamais vérifiée{/if}
              </p>
            </div>
            <div class="actions">
              <BoutonIcone icone={m.active ? 'pause' : 'lecture'} label="{m.active ? 'Mettre en pause' : 'Reprendre'} {m.name}" titre={m.active ? 'Mettre en pause' : 'Reprendre'} disabled={occupee === m.id} onclick={() => basculer(m)} />
              <BoutonIcone icone="crayon" label="Modifier {m.name}" titre="Modifier" onclick={() => (edition = m)} />
              <BoutonIcone icone="corbeille" label="Supprimer {m.name}" titre="Supprimer" disabled={occupee === m.id} onclick={() => supprimer(m)} />
            </div>
          </li>
        {/each}
      </ul>
    </section>
  {/each}
  <footer><span>{moi?.name}</span>{@render deconnexion()}</footer>
{/if}

{#if edition}
  <Formulaire surveillance={edition === 'nouvelle' ? null : edition} groupes={parGroupe(liste ?? []).map((g) => g.nom).filter(Boolean)} onfermer={() => (edition = null)} onenregistre={enregistree} />
{/if}

<style>
  .bloc { margin-top: 32px; }
  .titre { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 12px; margin-top: 40px; }
  h1 { font-size: 34px; }
  section { margin-top: 28px; }
  h2 { margin-bottom: 12px; font-size: 20px; }
  .lignes { padding: 0 20px; }
  li { display: flex; align-items: center; gap: 12px; padding: 14px 0; }
  .infos { flex: 1; min-width: 0; }
  p { margin: 0; }
  .nom { display: flex; flex-wrap: wrap; align-items: center; gap: 2px 12px; }
  .nom b { overflow-wrap: anywhere; }
  .cible { margin-top: 2px; overflow-wrap: anywhere; color: var(--encre-2); }
  .erreur { color: var(--danger); font-size: 14px; overflow-wrap: anywhere; }
  .suivi { color: var(--gris); font-size: 13px; }
  .actions { display: flex; flex: none; }
  footer { display: flex; align-items: center; justify-content: space-between; margin-top: 32px; color: var(--gris); font-size: 14px; }
  @media (max-width: 520px) { li { flex-direction: column; align-items: stretch; gap: 4px; } .actions { align-self: flex-end; } }
</style>
