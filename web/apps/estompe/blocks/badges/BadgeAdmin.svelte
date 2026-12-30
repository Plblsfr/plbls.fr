<script lang="ts">
  import { Alerte, Icon, Modal, confirmer, Bouton, BoutonFichier, pluriel } from '@plbls/ui-svelte'
  import { completerEntete } from '../../../../socle/lib/entete.svelte'
  import Avatar from '../../components/Avatar.svelte'
  import BadgeIcon from './BadgeIcon.svelte'
  import ChoixCompteEstompe, { type CompteChoisi } from '../../components/ChoixCompteEstompe.svelte'
  import { api } from '../../lib/api'
  import { app } from '../../lib/store.svelte'
  import { notify } from '../../../../socle/lib/ui'
  import { router } from '../../../../socle/lib/route.svelte'
  import { squareAvatar } from '../avatars/avatars.svelte'
  import BrouillonRepris from '../../../../socle/components/BrouillonRepris.svelte'
  import { Saisie } from '../../../../socle/lib/saisies.svelte'
  import { tick } from 'svelte'
  import { BADGE_ICON_ACCEPT, BADGE_SORTS, badgeIconProblem, filterBadges, type BadgeSort } from './badges'
  import type { AdminBadge } from '../../lib/types'

  let { badges, reload, fail }: { badges: AdminBadge[]; reload: () => Promise<unknown>; fail: (e: unknown) => void } = $props()

  const query = $derived(router.parametre('q'))
  const sort = $derived((router.parametre('tri') || 'order') as BadgeSort)
  const shown = $derived(filterBadges(badges, query, sort))

  // null : modal fermé ; 'new' : création ; sinon identifiant du badge ouvert
  let open = $state<string | null>(null)
  let busy = $state(false)
  let message = $state('')
  let brouillon = $state.raw(new Saisie('badge:nouveau', { name: '', description: '', color: '#3b82f6', sort_order: 0 }))
  const form = $derived(brouillon.valeur)
  $effect(() => { if (open) brouillon.garder() })
  let cree = $state(false)
  let donner = $state<HTMLElement>()
  let icon = $state<{ blob: Blob; url: string } | null>(null)
  let dropIcon = $state(false)
  const current = $derived(badges.find((b) => b.id === open))

  function show(b?: AdminBadge) {
    brouillon = new Saisie(`badge:${b?.id ?? 'nouveau'}`, b ? { name: b.name, description: b.description, color: b.color, sort_order: b.sort_order } : { name: '', description: '', color: '#3b82f6', sort_order: 0 })
    cree = false
    open = b ? b.id : 'new'
    clearIcon()
    message = ''
    picked = []
  }
  function close() { open = null; clearIcon() }
  function clearIcon() {
    if (icon) URL.revokeObjectURL(icon.url)
    icon = null
    dropIcon = false
  }

  async function pickIcon([file]: File[]) {
    message = badgeIconProblem(file)
    if (message) return
    try {
      // SVG envoyé tel quel (nettoyé par le serveur) ; image matricielle recadrée en carré
      const blob = file.type === 'image/svg+xml' ? file : await squareAvatar(file)
      clearIcon()
      icon = { blob, url: URL.createObjectURL(blob) }
    } catch {
      message = "Image illisible."
    }
  }

  async function save() {
    busy = true
    message = ''
    try {
      const body = { ...form, name: form.name.trim(), description: form.description.trim(), sort_order: Number(form.sort_order) || 0 }
      let id = open!
      const nouveau = id === 'new'
      if (nouveau) {
        id = (await api.createBadge(body)).id
        brouillon.enregistree(`badge:${id}`)
        open = id
      } else {
        await api.updateBadge(id, body)
        brouillon.enregistree()
      }
      if (icon) await api.setBadgeIcon(id, icon.blob)
      else if (dropIcon) await api.deleteBadgeIcon(id)
      clearIcon()
      await reload()
      if (!nouveau) {
        close()
        notify.ok('Badge enregistré.')
        return
      }
      cree = true
      await tick()
      donner?.scrollIntoView?.({ block: 'nearest' })
      donner?.querySelector('input')?.focus()
    } catch (e) {
      message = String((e as Error).message ?? e)
      await reload().catch(() => {})
    } finally {
      busy = false
    }
  }

  async function remove() {
    if (!current) return
    const n = current.holders.length
    if (!(await confirmer({ titre: 'Supprimer le badge ?', message: `Supprimer le badge « ${current.name} » ? ${n ? `Il sera retiré à ${count(n).toLowerCase()}.` : 'Personne ne le détient.'} Cette action est définitive.`, action: 'Supprimer', destructif: true }))) return
    busy = true
    try {
      brouillon.abandonner()
      await api.deleteBadge(open!)
      await reload()
      close()
    } catch (e) { fail(e) } finally { busy = false }
  }

  let picked = $state<CompteChoisi[]>([])

  async function grant() {
    if (!current || !picked.length) return
    try {
      const r = await api.grantBadges(current.id, picked.map((u) => u.pseudo))
      message = r.missing.length ? `Comptes introuvables : ${r.missing.join(', ')}` : ''
      picked = []
      await reload()
    } catch (e) { fail(e) }
  }
  const revoke = async (pseudo: string, nom: string) => {
    const badge = current!
    if (!(await confirmer({ titre: 'Retirer le badge', message: `Retirer « ${badge.name} » à ${nom} ?`, action: 'Retirer', destructif: true }))) return
    try {
      await api.revokeBadge(badge.id, pseudo)
      await reload()
      notify.ok(`Badge retiré à ${nom}.`)
    } catch (e) { fail(e) }
  }
  const annuler = () => {
    brouillon.abandonner()
    close()
  }
  const count = (n: number) => (n === 0 ? 'Personne ne l’a' : pluriel(n, 'personne'))

  completerEntete(() => ({ recherche: { label: 'Rechercher un badge', valeur: query, oninput: (v) => router.regler({ q: v }) }, action }))
</script>

{#snippet action()}<Bouton onclick={() => show()}><Icon name="plus" size={16} />Créer un badge</Bouton>{/snippet}

<div class="bar">
  <select class="plbls-select bar-sort" aria-label="Trier par" bind:value={() => sort, (v) => router.regler({ tri: v === 'order' ? '' : v })}>
    {#each BADGE_SORTS as [v, label]}<option value={v}>{label}</option>{/each}
  </select>
</div>

<ul class="grid">
  {#each shown as b (b.id)}
    <li>
      <button class="bd" onclick={() => show(b)} aria-label="Modifier le badge {b.name}{b.description ? `, ${b.description}` : ''}, {count(b.holders.length)}" style:--accent={b.color}>
        <span class="bi"><BadgeIcon badge={b} size={26} /></span>
        <span class="bd-txt">
          <b class="v-ell">{b.name}</b>
          {#if b.description}<span class="v-note desc">{b.description}</span>{/if}
          <span class="v-note">{count(b.holders.length)}</span>
        </span>
      </button>
    </li>
  {:else}<li class="v-note">{badges.length ? 'Aucun badge ne correspond' : 'Aucun badge'}</li>{/each}
</ul>

{#if open}
  <Modal title={current ? 'Modifier le badge' : 'Nouveau badge'} wide onclose={close}>
    <div class="stk">
      {#if brouillon.repris}<BrouillonRepris onabandonner={() => brouillon.abandonner()} />{/if}
      <form id="bd-form" class="stk" onsubmit={(e) => { e.preventDefault(); void save() }}>
        <div class="icon-row" style:--accent={form.color}>
          <span class="bi big" title="Aperçu">
            {#if icon}<img src={icon.url} alt="" width="44" height="44" />
            {:else if current && !dropIcon}<BadgeIcon badge={current} size={44} />
            {:else}<Icon name="medaille" size={32} />{/if}
          </span>
          <span class="bi real" title="Aperçu à la taille réelle">
            {#if icon}<img src={icon.url} alt="" width="12" height="12" />
            {:else if current && !dropIcon}<BadgeIcon badge={current} size={12} />{/if}
          </span>
          <div class="stk tight grow">
            <span class="v-note">Icône : SVG, WebP, PNG ou JPEG (carrée, 512 px au plus)</span>
            <div class="row-w">
              <BoutonFichier compact accept={BADGE_ICON_ACCEPT} onfichiers={pickIcon}>Choisir une image</BoutonFichier>
              {#if icon || (current?.icon_version && !dropIcon)}
                <button type="button" class="plbls-button plbls-button--compact plbls-button--discret dgr" onclick={() => { const had = !!icon; clearIcon(); dropIcon = !had || !!current?.icon_version }}>Retirer l'image</button>
              {/if}
            </div>
          </div>
        </div>
        <div class="plbls-field"><label class="plbls-field__label" for="bd-name">Nom</label><!-- svelte-ignore a11y_autofocus -->
        <input id="bd-name" class="plbls-input" bind:value={form.name} required minlength="2" maxlength="32" autofocus /></div>
        <div class="plbls-field"><label class="plbls-field__label" for="bd-desc">Description</label><input id="bd-desc" class="plbls-input" bind:value={form.description} maxlength="200" /></div>
        <div class="row-w">
          <div class="plbls-field grow"><label class="plbls-field__label" for="bd-color">Couleur d'accent</label><input id="bd-color" class="swatch" type="color" bind:value={form.color} /></div>
          <div class="plbls-field"><label class="plbls-field__label" for="bd-order">Ordre d'affichage</label><input id="bd-order" class="plbls-input v-mono num" type="number" min="0" max="9999" bind:value={form.sort_order} /></div>
        </div>
        {#if message}<p class="err" role="alert"><Icon name="alerte" size={14} />{message}</p>{/if}
      </form>

      {#if current}
        <section class="stk holders-sec" aria-label="Qui a ce badge" bind:this={donner}>
          {#if cree}<Alerte ton="ok">Badge créé. À qui le donner ?</Alerte>{/if}
          <h3 class="v-lbl">{count(current.holders.length)}</h3>
          <ul class="holders">
            {#each current.holders as h (h.id)}
              <li class="v-chip">
                <Avatar pseudo={h.pseudo} userId={h.id} size="sm" />
                <span class="v-ell">{app.nomDe(h.id, h.pseudo)}</span>
                <button class="chip-x" onclick={() => revoke(h.pseudo, app.nomDe(h.id, h.pseudo))} aria-label="Retirer à {app.nomDe(h.id, h.pseudo)}" title="Retirer"><Icon name="x" size={12} /></button>
              </li>
            {/each}
          </ul>
          <div class="stk tight">
            <ChoixCompteEstompe label="Donner ce badge à" exclus={[...current.holders, ...picked].map((h) => h.id)} action="Ajouter" onchoix={(c) => (picked = [...picked, c])} />
            {#if picked.length}
              <div class="row-w">
                {#each picked as u (u.id)}
                  <span class="v-chip on">{u.nom} <button type="button" class="chip-x" onclick={() => (picked = picked.filter((p) => p.id !== u.id))} aria-label="Ne pas ajouter {u.nom}"><Icon name="x" size={12} /></button></span>
                {/each}
                <Bouton compact onclick={grant}>Donner à {pluriel(picked.length, 'personne')}</Bouton>
              </div>
            {/if}
          </div>
        </section>
      {/if}
      <div class="v-actions">
        {#if current}<button type="button" class="plbls-button plbls-button--discret dgr" onclick={remove}>Supprimer</button>{/if}
        <span class="grow"></span>
        <Bouton variante="contour" onclick={cree ? close : annuler}>{cree ? 'Terminer' : 'Annuler'}</Bouton>
        <Bouton type="submit" form="bd-form" disabled={busy}>{current ? 'Enregistrer' : 'Créer'}</Bouton>
      </div>
    </div>
  </Modal>
{/if}

<style>
  .bar { display: flex; flex-wrap: wrap; gap: 8px; }
  .bar-sort { width: auto; flex: 0 1 220px; }
  .grow { flex: 1 1 auto; min-width: 0; }
  .grid { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 18rem), 1fr)); gap: 12px; }
  .bd { width: 100%; height: 100%; display: flex; align-items: flex-start; gap: 14px; padding: 16px; text-align: left; cursor: pointer; border: 0; border-radius: var(--r-l); background: var(--surface); color: inherit; font: inherit;
    box-shadow: inset 3px 0 0 var(--accent), var(--o1); transition: background var(--d) var(--sortie), box-shadow var(--d) var(--sortie); }
  .bd:hover { background: var(--surface-2); box-shadow: inset 3px 0 0 var(--accent), var(--o2); }
  .bd:focus-visible { outline: none; box-shadow: inset 3px 0 0 var(--accent), var(--anneau); }
  .bd-txt { display: flex; flex-direction: column; gap: 2px; min-width: 0; flex: 1; }
  .bi { display: grid; place-items: center; flex: none; width: 44px; height: 44px; border-radius: 14px; background: color-mix(in srgb, var(--accent) 18%, var(--surface)); color: color-mix(in srgb, var(--accent) 70%, var(--encre)); font-size: 22px; }
  .bi.big { width: 72px; height: 72px; border-radius: 22px; }
  .bi.real { width: 18px; height: 18px; border-radius: 6px; font-size: var(--t-min); }
  .desc { color: var(--gris); display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; font-size: 14px; }
  .icon-row { display: flex; gap: 16px; align-items: center; flex-wrap: wrap; }
  .stk { display: flex; flex-direction: column; gap: 14px; }
  .stk.tight { gap: 6px; }
  .row-w { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .num { width: 7rem; }
  .swatch { width: 42px; height: 42px; padding: 0; border: 0; border-radius: var(--r-s); background: none; cursor: pointer; }
  .swatch::-webkit-color-swatch-wrapper { padding: 0; }
  .swatch::-webkit-color-swatch { border: 0; border-radius: var(--r-s); box-shadow: inset 0 0 0 1px var(--trait-fort); }
  .swatch::-moz-color-swatch { border: 0; border-radius: var(--r-s); }
  .swatch:focus-visible { outline: none; box-shadow: var(--anneau); }
  .err { display: flex; align-items: center; gap: 6px; margin: 0; color: var(--danger); font-size: 14px; }
  .dgr { color: var(--danger); }
  h3 { margin: 0; }
  .holders-sec { padding-top: 14px; box-shadow: 0 -1px 0 var(--trait); }
  .holders { list-style: none; margin: 0; padding: 0; display: flex; flex-wrap: wrap; gap: 6px; max-height: 14rem; overflow-y: auto; }
  .holders .v-chip { padding-left: 4px; max-width: 100%; }
  .holders :global(.av) { width: 20px; height: 20px; font-size: var(--t-min); }
  .chip-x { display: inline-flex; padding: 2px; margin-right: -4px; border: 0; border-radius: var(--r-p); background: none; color: inherit; opacity: 0.7; cursor: pointer; }
  .chip-x:hover { opacity: 1; background: var(--papier-3); }
  .chip-x:focus-visible { outline: none; opacity: 1; box-shadow: var(--anneau); }
  @media (pointer: coarse) { .chip-x { padding: 8px; margin: -6px -8px -6px 0; } }
</style>
