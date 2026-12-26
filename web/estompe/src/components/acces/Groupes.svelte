<script lang="ts">
  import { Attente, BoutonIcone, confirmer, ChampDate, Etiquette, Icon, Modal, pluriel, Bouton } from '@plbls/ui-svelte'
  import { completerEntete } from '../../lib/entete.svelte'
  import { charger, ecrire, enc, executer, nomCompte, quand, versIso, type Catalogue, type GroupeDetail, type GroupeResume } from '../../lib/acces.svelte'
  import { router } from '../../lib/route.svelte'
  import ChoixCompte from './ChoixCompte.svelte'
  import FormLiaison from './FormLiaison.svelte'
  import FormRegle from './FormRegle.svelte'
  import ListeLiaisons from './ListeLiaisons.svelte'
  import ListeRegles from './ListeRegles.svelte'

  let { catalogue }: { catalogue: Catalogue } = $props()
  const groupes = charger<GroupeResume[]>(() => '/groups')
  const choisi = $derived(router.parametre('groupe'))
  const detail = charger<GroupeDetail>(() => (choisi ? `/groups/${choisi}` : null))
  let nom = $state('')
  let expire = $state('')
  let creation = $state(false)
  completerEntete(() => ({ action }))
  const recharger = () => { detail.reload(); groupes.reload() }

  const creer = async (e: SubmitEvent) => {
    e.preventDefault()
    const g = await executer(ecrire<GroupeDetail>('POST', '/groups', { name: nom }), 'Groupe créé')
    if (g) { nom = ''; creation = false; groupes.reload(); router.ouvrirFiche('groupe', g.id) }
  }
  const ajouter = async (sub: string) => {
    if ((await executer(ecrire('PUT', `/groups/${choisi}/members/${enc(sub)}`, { expires_at: versIso(expire) }), 'Membre ajouté')) !== null) { expire = ''; recharger() }
  }
  const retirer = async (sub: string, qui: string) => {
    if (!(await confirmer({ titre: 'Retirer du groupe', message: `Retirer ${qui} du groupe ?`, action: 'Retirer', destructif: true }))) return
    if ((await executer(ecrire('DELETE', `/groups/${choisi}/members/${enc(sub)}`), 'Membre retiré')) !== null) recharger()
  }
  const supprimer = async (g: GroupeDetail) => {
    if (!(await confirmer({ titre: 'Supprimer le groupe', message: `Supprimer « ${g.name} » ? ${g.members.length ? `${pluriel(g.members.length, 'membre perd', 'membres perdent')} les rôles et les droits du groupe.` : 'Il n’a aucun membre.'}`, action: 'Supprimer', destructif: true }))) return
    if ((await executer(ecrire('DELETE', `/groups/${g.id}`), 'Groupe supprimé')) !== null) { router.fermerFiche('groupe'); groupes.reload() }
  }
</script>

{#snippet action()}<Bouton onclick={() => (creation = true)}><Icon name="plus" size={16} />Créer un groupe</Bouton>{/snippet}

<div class="perm-cols acc-cols" class:acc-ouvert={!!choisi}>
  <section class="v-card perm-carte acc-liste">
    <h2 class="perm-t2">Groupes</h2>
    {#if groupes.data === null}
      <Attente erreur={groupes.error} reessayer={groupes.reload} />
    {:else}
      <div class="perm-lignes">
        {#each groupes.data as g (g.id)}
          <button type="button" class="perm-ligne" aria-current={choisi === g.id} onclick={() => router.ouvrirFiche('groupe', g.id)}>
            <b>{g.name}</b><span class="v-mute">{pluriel(g.members_count, 'membre')} · {pluriel(g.roles_count, 'rôle')}</span>
          </button>
        {:else}
          <p class="v-note">Aucun groupe. Un groupe reçoit des rôles et des droits une fois pour tous ses membres.</p>
        {/each}
      </div>
    {/if}
  </section>

  {#if !choisi}
    {#if groupes.data?.length}<section class="v-card perm-carte perm-vide"><p class="v-note">Choisis un groupe.</p></section>{/if}
  {:else if detail.data === null}
    <section class="v-card perm-carte"><Attente erreur={detail.error} reessayer={detail.reload} /></section>
  {:else}
    {@const g = detail.data}
    <section class="v-card perm-carte acc-fiche">
      <div class="perm-tete">
        <BoutonIcone icone="gauche" label="Retour aux groupes" class="acc-retour" onclick={() => router.fermerFiche('groupe')} />
        <h2 class="perm-t">{g.name}</h2>
        <Bouton variante="contour" compact onclick={() => supprimer(g)}>Supprimer</Bouton>
      </div>
      <h3 class="perm-t2">Membres</h3>
      {#if g.members.length === 0}<p class="v-note">Aucun membre.</p>{:else}
        <div class="perm-defile">
          <table class="perm-tb">
            <thead><tr><th scope="col">Personne</th><th scope="col">Expire</th><th scope="col">Ajouté</th><th scope="col"><span class="v-sr">Actions</span></th></tr></thead>
            <tbody>
              {#each g.members as m (m.account.sub)}
                <tr>
                  <td><b>{nomCompte(m.account)}</b>{#if !m.account.in_keycloak} <Etiquette ton="danger">n’a plus de compte plbls.fr</Etiquette>{/if}</td>
                  <td class="v-note" data-c="Expire">{m.expires_at ? quand(m.expires_at) : 'jamais'}</td>
                  <td class="v-note" data-c="Ajouté">{quand(m.added_at)}</td>
                  <td class="perm-act"><button class="perm-suppr" onclick={() => retirer(m.account.sub, nomCompte(m.account))}>Retirer</button></td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
      <div class="perm-form perm-form--haut">
        <div class="plbls-field perm-compte"><label class="plbls-field__label" for="acc-g-membre">Ajouter une personne</label><ChoixCompte id="acc-g-membre" label="Ajouter une personne" onPick={(c) => ajouter(c.sub)} /></div>
        <div class="plbls-field"><label class="plbls-field__label" for="acc-g-exp">Jusqu'au (facultatif)</label><ChampDate id="acc-g-exp" type="datetime-local" bind:value={expire} /></div>
      </div>
      <h3 class="perm-t2">Rôles du groupe</h3>
      <ListeLiaisons liaisons={g.bindings} onChange={recharger} vide="Aucun rôle." />
      <details class="perm-nouveau"><summary>Donner un rôle au groupe</summary><FormLiaison {catalogue} sujet="group" id={g.id} onDone={recharger} /></details>
      <h3 class="perm-t2">Droits à part du groupe</h3>
      <ListeRegles regles={g.rules} {catalogue} onChange={recharger} vide="Aucun droit à part." />
      <details class="perm-nouveau"><summary>Donner ou refuser un droit au groupe</summary><FormRegle {catalogue} sujet="group" id={g.id} onDone={recharger} /></details>
    </section>
  {/if}
</div>

{#if creation}
  <Modal title="Créer un groupe" onclose={() => (creation = false)}>
    <form class="perm-form" onsubmit={creer}>
      <!-- svelte-ignore a11y_autofocus -->
      <div class="plbls-field"><label class="plbls-field__label" for="acc-g-nom">Nom</label><input class="plbls-input" id="acc-g-nom" bind:value={nom} maxlength="80" required autofocus /></div>
      <Bouton type="submit">Créer</Bouton>
    </form>
  </Modal>
{/if}
