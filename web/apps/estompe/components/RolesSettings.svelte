<script lang="ts">
  import { Icon, confirmer, garder, Interrupteur, EtatVide, BoutonIcone, ChampRecherche, Etiquette, Bouton, Alerte, BarreActions } from '@plbls/ui-svelte'
  import { tick } from 'svelte'
  import { app } from '../lib/store.svelte'
  import { fermableParRetour } from '../../../socle/lib/retour'
  import { api } from '../lib/api'
  import { notify } from '../../../socle/lib/ui'
  import { membresProposes } from '../lib/destinataires'
  import { PERM_GROUPS, rankOf, shownName } from '../lib/roles'
  import type { PermKey, Role, ServerDetail } from '../lib/types'

  import Avatar from './Avatar.svelte'
  import ChoixDestinataire from './ChoixDestinataire.svelte'

  let { detail }: { detail: ServerDetail } = $props()

  const sid = $derived(detail.server.id)
  const owner = $derived(detail.server.owner_id === app.meId)
  const myTop = $derived(rankOf(detail, app.meId))
  const mine = $derived<PermKey[]>(detail.permissions ?? [])
  const roles = $derived(detail.roles ?? [])
  const list = $derived(roles.filter((r) => !r.is_default))
  const everyone = $derived(roles.find((r) => r.is_default))

  let selectedId = $state<string | null>(null)
  type Brouillon = { name: string; color: string; icon: string; hoist: boolean; permissions: PermKey[] }
  let draft = $state<Brouillon | null>(null)
  let depart = $state('')
  const empreinte = (b: Brouillon) => JSON.stringify([b.name.trim(), b.color, b.icon, b.hoist, [...b.permissions].sort()])
  const modifie = $derived(!!draft && empreinte(draft) !== depart)
  let query = $state('')
  let permQuery = $state('')
  const groups = $derived(PERM_GROUPS.map((g) => ({ ...g, perms: g.perms.filter((p) => !permQuery.trim() || `${p.label} ${p.desc}`.toLowerCase().includes(permQuery.trim().toLowerCase())) })).filter((g) => g.perms.length))
  let dragId = $state<string | null>(null)

  const refermer = async () => { if (await quitter()) { selectedId = null; draft = null } }
  $effect(() => { if (selectedId) return fermableParRetour(() => void refermer()) })

  const selected = $derived(roles.find((r) => r.id === selectedId))
  // Un rôle au niveau du tien ou au-dessus se consulte sans se modifier (« @tout le monde » : seulement ses permissions).
  const editable = $derived(!!selected && (selected.is_default || owner || selected.position < myTop))
  const movable = (r: Role) => owner || r.position < myTop

  function select(r: Role) {
    selectedId = r.id
    draft = { name: r.name, color: r.color, icon: r.icon, hoist: r.hoist, permissions: [...r.permissions] }
    depart = empreinte(draft)
    query = ''
    permQuery = ''
  }

  async function run(fn: () => Promise<unknown>, ok?: string) {
    try {
      await fn()
      if (ok) notify.ok(ok)
      return true
    } catch (e) {
      notify.error(e)
      return false
    }
  }

  export const aGarder = () => modifie
  export const quitter = async () => !modifie || (await garder(`Le rôle « ${selected?.name ?? ''} » a été modifié.`, save))
  const changer = async (r: Role) => { if (r.id !== selectedId && (await quitter())) select(r) }

  const create = async () => (await quitter()) && run(async () => {
    const r = await api.createRole(sid, { name: 'Nouveau rôle', color: '', icon: '', hoist: false, permissions: [] })
    select(r)
    await tick()
    champNom?.focus()
    champNom?.select()
  })
  let champNom = $state<HTMLInputElement>()

  const save = () => run(async () => {
    if (!selected || !draft) return
    select(await api.updateRole(sid, selected.id, { ...draft, name: draft.name.trim() }))
  }, 'Rôle enregistré')

  const remove = async () => {
    if (!selected || !(await confirmer({ titre: 'Supprimer le rôle', message: `Supprimer le rôle « ${selected.name} » ? Ses membres le perdent aussitôt.`, action: 'Supprimer le rôle', destructif: true }))) return
    void run(async () => {
      await api.deleteRole(sid, selected!.id)
      selectedId = null
      draft = null
    })
  }

  function toggle(key: PermKey, on: boolean) {
    if (!draft) return
    draft.permissions = on ? [...draft.permissions, key] : draft.permissions.filter((k) => k !== key)
  }

  const canChange = (key: PermKey) => owner || mine.includes(key)

  // Ordre : du plus élevé au plus bas ; un rôle ne passe pas au-dessus de ceux que l'on ne peut pas déplacer.
  async function reorder(from: number, to: number) {
    if (from === to || to < 0 || to >= list.length || !movable(list[from]) || !movable(list[to])) return
    const ids = list.map((r) => r.id)
    ids.splice(to, 0, ...ids.splice(from, 1))
    await run(() => api.reorderRoles(sid, ids))
  }

  const members = $derived(selected ? detail.members.filter((m) => m.roles?.includes(selected.id)) : [])
  const manageable = (id: string) => owner ? true : myTop > rankOf(detail, id)
  const proposes = $derived(selected ? membresProposes(sid, (m) => !m.roles?.includes(selected.id) && manageable(m.id)) : [])
  const setMember = (uid: string, on: boolean) => run(async () => { await api.setMemberRole(sid, uid, selected!.id, on); query = '' })
</script>

<div class="roles-cadre">
<div class="roles" class:ouvert={!!selected && !!draft}>
  <div class="role-list">
    <div class="role-list-h"><span class="v-eyebrow grow">Rôles · {list.length + (everyone ? 1 : 0)}</span><Bouton variante="contour" compact onclick={create}><Icon name="plus" size={16} />Créer un rôle</Bouton></div>
    <div class="role-rows" role="list">
    {#each list as r, i (r.id)}
      <div
        class="role-row"
        class:active={r.id === selectedId}
        role="listitem"
        draggable={movable(r)}
        ondragstart={() => (dragId = r.id)}
        ondragover={(e) => { if (dragId) e.preventDefault() }}
        ondrop={(e) => { e.preventDefault(); const from = list.findIndex((x) => x.id === dragId); dragId = null; void reorder(from, i) }}
      >
        <button class="role-name" aria-current={r.id === selectedId ? 'true' : undefined} onclick={() => changer(r)}>
          <span class="swatch" class:none={!r.color} style:background={r.color || undefined} aria-hidden="true"></span>
          <span class="grow v-ell">{`${r.icon} ${r.name}`.trim()}</span>
          {#if r.hoist}<Etiquette>séparé</Etiquette>{/if}
        </button>
        {#if movable(r)}
          <span class="role-move">
            <BoutonIcone icone="up" label="Monter {r.name}" taille="sm" tailleIcone={14} onclick={() => reorder(i, i - 1)} disabled={i === 0 || !movable(list[i - 1])} />
            <BoutonIcone icone="bas" label="Descendre {r.name}" taille="sm" tailleIcone={14} onclick={() => reorder(i, i + 1)} disabled={i === list.length - 1} />
          </span>
        {/if}
      </div>
    {/each}
    {#if everyone}
      <div class="role-row" role="listitem" class:active={everyone.id === selectedId}>
        <button class="role-name" aria-current={everyone.id === selectedId ? 'true' : undefined} onclick={() => changer(everyone)}><span class="swatch none" aria-hidden="true"></span><span class="grow v-ell v-mute">{everyone.name}</span></button>
      </div>
    {/if}
    </div>
    <p class="v-note role-help">Les rôles du haut l'emportent. On ne gère que les rôles situés sous le sien. Réordonne avec les flèches<span class="role-glisser">&nbsp;ou en les faisant glisser</span>.</p>
  </div>

  {#if selected && draft}
    <form class="role-edit" onsubmit={(e) => { e.preventDefault(); void save() }}>
      <Bouton variante="discret" compact class="role-retour" onclick={refermer}>‹ Tous les rôles</Bouton>
      {#if !editable}<Alerte ton="attention" icone="cadenas" class="role-ro">Ce rôle est au niveau du tien ou au-dessus : lecture seule.</Alerte>{/if}
      <fieldset class="role-fs" disabled={!editable}>
        {#if !selected.is_default}
          <div class="role-id">
            <div class="plbls-field">
              <label class="plbls-field__label" for="r-name">Nom</label>
              <input id="r-name" class="plbls-input" bind:this={champNom} bind:value={draft.name} maxlength="30" required />
            </div>
            <div class="plbls-field">
              <label class="plbls-field__label" for="r-color">Couleur</label>
              <div class="role-colors">
                <input id="r-color" class="role-color" type="color" value={draft.color || '#99aab5'} oninput={(e) => draft && (draft.color = e.currentTarget.value)} />
                {#if draft.color}<Bouton variante="discret" compact onclick={() => draft && (draft.color = '')}>Aucune</Bouton>{:else}<span class="v-note">Aucune</span>{/if}
              </div>
            </div>
            <div class="plbls-field">
              <label class="plbls-field__label" for="r-icon">Icône (emoji)</label>
              <input id="r-icon" class="plbls-input" bind:value={draft.icon} maxlength="8" placeholder="facultatif" />
            </div>
          </div>
          <Interrupteur bind:checked={draft.hoist}>Afficher séparément dans la liste des membres</Interrupteur>
        {:else}
          <p class="v-note">Appliqué à tous les membres, il ne se supprime pas. Les rôles s'ajoutent à ces permissions.</p>
        {/if}

        <div class="perms-h">
          <span class="v-eyebrow grow">Permissions</span>
          <ChampRecherche class="perm-filter" label="Filtrer les permissions" placeholder="Filtrer" bind:valeur={permQuery} />
        </div>
        {#each groups as g (g.title)}
          <div class="perm-group">
            <b class="perm-title">{g.title}</b>
            <div class="perm-grid">
              {#each g.perms as p (p.key)}
                <Interrupteur class="role-perm" checked={draft.permissions.includes(p.key)} disabled={!canChange(p.key)} onchange={(coche) => toggle(p.key, coche)}>{p.label}<span class="v-note perm-desc">{p.desc}</span></Interrupteur>
              {/each}
            </div>
          </div>
        {:else}
          <p class="v-note">Aucune permission ne correspond.</p>
        {/each}
        <p class="v-note role-info"><Icon name="info" size={14} />Tu ne peux accorder ou retirer que des permissions que tu as toi-même.</p>
      </fieldset>

      {#if !selected.is_default}
        <section class="role-members" aria-label="Membres du rôle">
          <span class="v-eyebrow">Membres · {members.length}</span>
          <div class="chips">
            {#each members as m (m.id)}
              <span class="v-chip">
                <Avatar pseudo={m.pseudo} userId={m.id} serverId={sid} size="sm" /><span class="v-ell">{shownName(m)}</span>
                {#if editable && manageable(m.id)}<button type="button" class="chip-x" onclick={() => setMember(m.id, false)} aria-label="Retirer {shownName(m)} du rôle"><Icon name="x" size={12} /></button>{/if}
              </span>
            {:else}
              <span class="v-note">Personne n'a ce rôle.</span>
            {/each}
          </div>
          {#if editable}
            <ChoixDestinataire label="Ajouter un membre" placeholder="Ajouter un membre : nom ou pseudo" gens={proposes} action="Ajouter" vide="Tout le monde a déjà ce rôle." introuvable="Personne de ce nom sur ce serveur." bind:recherche={query} onchoix={(d) => void setMember(d.cle, true)} />
          {/if}
        </section>
      {/if}

      {#if editable}
        <BarreActions active={false}>
          {#if !selected.is_default}<button type="button" class="plbls-button plbls-button--discret danger" onclick={remove}>Supprimer le rôle</button>{/if}
          <Bouton type="submit" disabled={!draft.name.trim()}>Enregistrer</Bouton>
        </BarreActions>
      {/if}
    </form>
  {:else}
    <div class="role-edit"><EtatVide icone="couronne">Choisis un rôle pour le modifier, ou crées-en un.</EtatVide></div>
  {/if}
</div>
</div>

<style>
  .roles-cadre { flex: 1; display: flex; flex-direction: column; min-height: 0; container-type: inline-size; }
  .roles { flex: 1; display: grid; grid-template-columns: minmax(0, 1fr); min-height: 0; overflow-y: auto; }
  .role-rows { display: flex; flex-direction: column; gap: 2px; }
  :global(.role-retour) { display: none; align-self: flex-start; }
  .role-list { display: flex; flex-direction: column; gap: 2px; padding: 14px 10px; }
  .role-list-h { display: flex; align-items: center; gap: 8px; padding: 0 4px 10px 6px; }
  .role-row { display: flex; align-items: center; gap: 2px; border-radius: var(--r-s); }
  .role-row.active { background: var(--surface); box-shadow: var(--o1); }
  .role-name { display: flex; align-items: center; gap: 8px; flex: 1; min-width: 0; height: 42px; padding: 0 8px; border: 0; border-radius: var(--r-s); background: transparent; color: var(--encre-2); font: inherit; font-size: 14px; text-align: left; cursor: pointer; }
  .role-name:hover { background: var(--papier-2); color: var(--encre); }
  .role-row.active .role-name { color: var(--encre); font-weight: 600; }
  .role-row.active .role-name:hover { background: transparent; }
  .role-name:focus-visible { outline: none; box-shadow: var(--anneau); }
  .role-row[draggable='true'] { cursor: grab; }
  .swatch { width: 12px; height: 12px; border-radius: 4px; flex: none; }
  .swatch.none { background: var(--trait-fort); }
  .role-move { display: flex; opacity: 0; }
  .role-row:hover .role-move, .role-row:focus-within .role-move, .role-row.active .role-move { opacity: 1; }
  .role-help { padding: 10px; font-size: 14px; }
  .role-edit { display: flex; flex-direction: column; gap: 20px; padding: 22px 32px; min-width: 0; }
  :global(.v-alert.role-ro) { align-items: center; }
  .role-fs { display: flex; flex-direction: column; gap: 16px; min-width: 0; border: 0; padding: 0; margin: 0; }
  .role-id { display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 12px; align-items: end; }
  .role-colors { display: flex; align-items: center; gap: 6px; height: 42px; }
  .role-color { width: 42px; height: 42px; padding: 0; border: 0; border-radius: var(--r-s); background: none; cursor: pointer; }
  .role-color::-webkit-color-swatch-wrapper { padding: 0; }
  .role-color::-webkit-color-swatch { border: 0; border-radius: var(--r-s); box-shadow: inset 0 0 0 1px var(--trait-fort); }
  .role-color::-moz-color-swatch { border: 0; border-radius: var(--r-s); }
  .role-color:focus-visible { outline: none; box-shadow: var(--anneau); }
  .perms-h { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; margin-top: 4px; }
  :global(.perm-filter) { width: min(240px, 100%); }
  .perms-h .v-eyebrow { flex: 1 0 auto; }
  .perm-group { display: flex; flex-direction: column; gap: 4px; }
  .perm-title { font-family: var(--f-titre); font-size: 15px; margin-top: 4px; }
  .perm-grid { display: flex; flex-direction: column; }
  .perm-grid :global(.role-perm) { padding: 10px 0; align-items: flex-start; box-shadow: 0 1px 0 var(--trait); }
  .perm-desc { display: block; font-size: 14px; }
  .role-info { display: flex; align-items: center; gap: 6px; font-size: 14px; }
  .role-members { display: flex; flex-direction: column; gap: 8px; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .chips :global(.av) { width: 20px; height: 20px; margin: 0 0 0 -4px; border-radius: 6px; font-size: var(--t-min); }
  .chip-x { display: inline-flex; padding: 2px; margin-right: -4px; border: 0; border-radius: var(--r-p); background: none; color: var(--gris); cursor: pointer; }
  .chip-x:hover { color: var(--encre); background: var(--papier-3); }
  .chip-x:focus-visible { outline: none; box-shadow: var(--anneau); }
  .danger { color: var(--danger); }
  @media (hover: none) { .role-move { opacity: 1; } }
  @media (pointer: coarse) { .role-name { height: 44px; } }
  @media (hover: none) { .role-glisser { display: none; } }
  @container (min-width: 661px) {
    .roles { grid-template-columns: 280px minmax(0, 1fr); grid-template-rows: minmax(0, 1fr); overflow: hidden; }
    .role-list { min-height: 0; overflow-y: auto; box-shadow: inset -1px 0 0 var(--trait); }
    .role-edit { min-height: 0; overflow-y: auto; }
  }
  @container (max-width: 660px) {
    .roles.ouvert .role-list, .roles:not(.ouvert) .role-edit { display: none; }
    :global(.role-retour) { display: inline-flex; }
    .role-edit { padding: 16px; }
  }
</style>
