<script lang="ts">
  import { Attente, Icon, Modal, pluriel, Bouton } from '@plbls/ui-svelte'
  import { completerEntete } from '../../lib/entete.svelte'
  import ChoixService from './ChoixService.svelte'
  import { charger, ecrire, executer, lire, type Catalogue, type Effet, type RoleDetail, type RoleResume } from '../../lib/acces.svelte'
  import { messageOf } from '../../lib/ui'
  import { router } from '../../lib/route.svelte'
  import RoleEditeur from './RoleEditeur.svelte'

  let { catalogue }: { catalogue: Catalogue } = $props()
  const roles = charger<RoleResume[]>(() => '/roles')
  let details = $state.raw<Record<string, RoleDetail> | null>(null)
  let erreurDetails = $state('')
  const choisi = $derived(router.parametre('role'))
  let cible = $state<string | null>(null)
  const app = $derived(router.parametre('app'))
  let nom = $state('')
  let creation = $state(false)
  completerEntete(() => (choisi ? {} : { action }))

  async function lireDetails() {
    const liste = roles.data
    if (!liste) return
    try {
      const lus = await Promise.all(liste.map((r) => lire<RoleDetail>(`/roles/${r.id}`)))
      if (liste !== roles.data) return
      details = Object.fromEntries(lus.map((r) => [r.id, r]))
      erreurDetails = ''
    } catch (e) {
      if (liste === roles.data) erreurDetails = messageOf(e, 'Impossible de lire ce que permet chaque rôle.')
    }
  }
  $effect(() => { if (roles.data) void lireDetails() })

  const courante = $derived(catalogue.apps.find((a) => a.key === app) ?? catalogue.apps[0])
  const categories = $derived.by(() => {
    const perms = (courante?.permissions ?? []).filter((p) => !p.obsolete_at)
    return [...new Set(perms.map((p) => p.category || 'Autres'))].map((c) => ({ nom: c, perms: perms.filter((p) => (p.category || 'Autres') === c) }))
  })
  const ETAT: Record<Effet | '', { mot: string; icone: 'ok' | 'x' | 'minus' }> = { allow: { mot: 'autorise', icone: 'ok' }, deny: { mot: 'refuse', icone: 'x' }, '': { mot: 'ne dit rien', icone: 'minus' } }
  const cellule = (role: string, permission: string) => {
    const regles = details?.[role]?.rules.filter((x) => x.permission === permission) ?? []
    return { effet: (regles.find((x) => x.resource === '*')?.effect ?? '') as Effet | '', exceptions: regles.filter((x) => x.resource !== '*').length }
  }
  const qui = (r: RoleResume) => (r.system === 'tout-le-monde' ? 'chaque compte connecté' : pluriel(r.accounts_count, 'utilisateur'))
  const ouvrir = (id: string, permission: string | null = null) => { cible = permission; router.ouvrirFiche('role', id) }
  const fermer = () => { router.fermerFiche('role'); roles.reload() }
  const creer = async (e: SubmitEvent) => {
    e.preventDefault()
    const r = await executer(ecrire<RoleDetail>('POST', '/roles', { name: nom, rules: [] }), 'Rôle créé')
    if (r) { nom = ''; creation = false; roles.reload(); ouvrir(r.id) }
  }
</script>

{#snippet action()}<Bouton onclick={() => (creation = true)}><Icon name="plus" size={16} />Créer un rôle</Bouton>{/snippet}

{#if choisi}
  {#key choisi}<RoleEditeur id={choisi} {catalogue} {cible} appInitiale={courante?.key} onChange={roles.reload} onBack={fermer} onDelete={fermer} />{/key}
{:else if roles.data === null}
  <Attente erreur={roles.error} reessayer={roles.reload} />
{:else if details === null}
  <Attente texte="Lecture des rôles…" erreur={erreurDetails} reessayer={lireDetails} />
{:else}
  <div class="perm-lignes acc-roles-l">
    {#each roles.data as r (r.id)}
      <button type="button" class="perm-ligne" onclick={() => ouvrir(r.id)}><b>{r.name}</b><span class="v-mute">{qui(r)}</span></button>
    {/each}
  </div>
  <div class="acc-outils acc-grille-o">
    <ChoixService valeur={courante?.key} onchange={(v) => router.regler({ app: v })} options={catalogue.apps.map((a) => ({ valeur: a.key, label: a.name }))} />
    <ul class="acc-legende" aria-label="Légende">
      <li><span class="acc-case" data-e="allow"><Icon name="ok" size={12} /></span>autorise</li>
      <li><span class="acc-case" data-e="deny"><Icon name="x" size={12} /></span>refuse</li>
      <li><span class="acc-case" data-e=""><Icon name="minus" size={12} /></span>ne dit rien</li>
    </ul>
  </div>
  <section class="v-card acc-grille-c">
    <div class="perm-defile">
      <table class="acc-grille">
        <thead>
          <tr>
            <th scope="col" class="acc-grille-p">Droit</th>
            {#each roles.data as r (r.id)}
              <th scope="col"><button class="acc-grille-r" onclick={() => ouvrir(r.id)}><b>{r.name}</b><span class="v-note">{qui(r)}</span><span class="acc-grille-m">Modifier</span></button></th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each categories as c (c.nom)}
            <tr class="acc-grille-cat"><th scope="colgroup" colspan={roles.data.length + 1}>{c.nom}</th></tr>
            {#each c.perms as p (p.name)}
              <tr>
                <th scope="row" class="acc-grille-p"><span>{p.label}</span></th>
                {#each roles.data as r (r.id)}
                  {@const x = cellule(r.id, p.name)}
                  <td>
                    <button class="acc-case" data-e={x.effet} aria-label="{r.name} {ETAT[x.effet].mot} {p.label}{x.exceptions ? `, ${x.exceptions} exception${x.exceptions > 1 ? 's' : ''}` : ''}" onclick={() => ouvrir(r.id, p.name)}><Icon name={ETAT[x.effet].icone} size={14} /></button>
                    {#if x.exceptions}<span class="acc-case-x">{x.exceptions} exception{x.exceptions > 1 ? 's' : ''}</span>{/if}
                  </td>
                {/each}
              </tr>
            {/each}
          {:else}
            <tr><td colspan={roles.data.length + 1} class="v-note">Ce service n’a aucun droit à régler.</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
  </section>
  <p class="v-note acc-grille-note">Une case ouvre l'éditeur du rôle sur ce droit. « Tout le monde » s'applique à chaque compte connecté, les autres rôles s'y ajoutent ; un refus l'emporte toujours sur un accord.</p>
{/if}

{#if creation}
  <Modal title="Créer un rôle" onclose={() => (creation = false)}>
    <form class="perm-form" onsubmit={creer}>
      <!-- svelte-ignore a11y_autofocus -->
      <div class="plbls-field"><label class="plbls-field__label" for="acc-role-nom">Nom</label><input class="plbls-input" id="acc-role-nom" bind:value={nom} maxlength="80" required autofocus /></div>
      <Bouton type="submit">Créer</Bouton>
    </form>
  </Modal>
{/if}
