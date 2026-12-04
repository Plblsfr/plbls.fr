<script lang="ts">
  import { onDestroy } from 'svelte'
  import Icon from '../../components/Icon.svelte'
  import { api } from '../../lib/api'
  import { confirmer } from '../../lib/confirm.svelte'
  import { menuFrom, type MenuItem } from '../../lib/ctxmenu.svelte'
  import { platform } from '../../lib/platform'
  import { hrefs, router } from '../../lib/route.svelte'
  import { notify } from '../../lib/ui'
  import { FICHIER_MAX, TYPES_FICHIER } from './api'
  import { Dictee } from './dictee.svelte'
  import { apercu } from './format'
  import type GriffonEditeur from './GriffonEditeur.svelte'
  import { griffon } from './griffon.svelte'
  import { hrefDossier, hrefNote, hrefTag, quand } from './vues'

  let { id, ondeplacer, onpartager }: { id: string; ondeplacer: () => void; onpartager: () => void } = $props()

  const note = $derived(griffon.notes[id])
  const lecture = $derived(!note || note.role === 'read' || !!note.deleted_at)
  const chemin = $derived(note ? griffon.chemin(note.folder_id) : [])
  const retro = $derived(note ? griffon.retroliens(id) : [])
  const titres = $derived(griffon.liste.filter((n) => !n.deleted_at && n.id !== id && n.title).map((n) => n.title))

  let editeur = $state<ReturnType<typeof GriffonEditeur>>()
  const chargement = import('./GriffonEditeur.svelte')
  const tags = $derived(griffon.tags.map((t) => t.tag))
  const dictee = new Dictee(() => platform.dictee)
  void dictee.verifier()
  onDestroy(() => { void dictee.arreter() })

  $effect(() => {
    id
    return () => { void dictee.arreter() }
  })

  function basculerDictee() {
    if (dictee.actif) { void dictee.arreter(); return }
    void dictee.demarrer((t) => editeur?.insererTexte(t))
  }

  async function joindre(f: File): Promise<string | null> {
    if (!TYPES_FICHIER.includes(f.type)) { notify.fail('Seules les images PNG, JPEG, GIF, WebP et les PDF peuvent être joints.'); return null }
    if (f.size > FICHIER_MAX) { notify.fail('Un fichier joint ne doit pas dépasser 10 Mo.'); return null }
    return griffon.joindre(id, f, f.name)
  }

  const inclusion = (titre: string) => {
    const n = griffon.parTitre(titre)
    if (!n || n.id === id) return null
    return { titre: n.title, apercu: apercu(n.content, 280), href: hrefNote(n.id) }
  }

  const apercuLien = async (url: string) => {
    if (griffon.reseau === 'hors-ligne') return null
    const p = await api.linkPreview(url)
    return { title: p.title, description: p.description, site: p.site_name }
  }

  function exporter() {
    if (!note) return
    const b = new Blob([note.content], { type: 'text/markdown;charset=utf-8' })
    const a = document.createElement('a')
    a.href = URL.createObjectURL(b)
    a.download = `${(note.title || 'note').replace(/[\\/:*?"<>|]+/g, '-').slice(0, 120)}.md`
    a.click()
    setTimeout(() => URL.revokeObjectURL(a.href), 1000)
  }

  async function supprimer() {
    if (!note) return
    const ok = await confirmer({ titre: 'Mettre la note à la corbeille ?', message: note.role === 'owner' ? `« ${note.title || 'Sans titre'} » restera dans la corbeille quelques semaines avant d’être effacée.` : `« ${note.title || 'Sans titre'} » ira dans la corbeille de la personne qui l’a partagée.`, action: 'Mettre à la corbeille', destructif: true })
    if (!ok) return
    const dossier = note.folder_id
    griffon.supprimerNote(id)
    router.go(dossier && griffon.dossiers[dossier] && !griffon.dossiers[dossier].deleted_at ? hrefDossier(dossier) : hrefs.griffon())
  }

  function menu(el: Element) {
    if (!note) return
    const items: MenuItem[] = [{ label: 'Exporter en Markdown', run: exporter }]
    if (!lecture) items.unshift({ label: 'Déplacer…', run: ondeplacer })
    if (note.role === 'owner' && !note.deleted_at) items.splice(1, 0, { label: 'Partager…', run: onpartager })
    if (!lecture) items.push({ label: 'Mettre à la corbeille', danger: true, sep: true, run: () => void supprimer() })
    menuFrom(el, items)
  }
</script>

{#if note}
  <article class="grf-note" aria-label={note.title || 'Sans titre'}>
    {#if note.deleted_at}
      <div class="plbls-alert plbls-alert--info grf-bandeau" role="status">
        <p class="plbls-alert__corps">Cette note est dans la corbeille depuis le {new Date(note.deleted_at).toLocaleDateString('fr-FR')}.</p>
        {#if note.role === 'owner'}<button class="plbls-button plbls-button--compact" onclick={() => griffon.restaurerNote(id)}><Icon name="retablis" size={14} />Restaurer</button>{/if}
      </div>
    {/if}
    <header class="grf-note-tete">
      <nav class="grf-fil" aria-label="Emplacement">
        {#if note.role === 'owner'}<a href={hrefs.griffon()}>Mes notes</a>{:else}<a href={hrefs.griffon('partages')}>Partagées</a>{/if}
        {#each chemin as d (d.id)}<span aria-hidden="true">/</span><a href={hrefDossier(d.id)}>{d.name}</a>{/each}
      </nav>
      <div class="grf-note-outils">
        {#if note.role === 'read'}<span class="grf-puce">Lecture seule</span>{:else if note.role === 'write'}<span class="grf-puce">Partagée avec toi</span>{/if}
        {#if dictee.disponible && !lecture}
          <button class="ib grf-micro" class:grf-enregistre={dictee.actif} aria-pressed={dictee.actif} aria-label={dictee.actif ? 'Arrêter la dictée' : 'Dicter'} title={dictee.actif ? 'Arrêter la dictée' : 'Dicter (sur l’appareil)'} onclick={basculerDictee}><Icon name={dictee.actif ? 'micoff' : 'mic'} size={18} /></button>
        {/if}
        <button class="ib" aria-haspopup="menu" aria-label="Options de la note" onclick={(e) => menu(e.currentTarget)}><Icon name="more" size={18} /></button>
      </div>
    </header>
    {#if dictee.actif || dictee.erreur}
      <p class="grf-dictee" role="status" aria-live="polite">
        {#if dictee.erreur}{dictee.erreur}{:else}<span class="grf-onde" aria-hidden="true"></span>{dictee.partiel || 'Je t’écoute…'}{/if}
      </p>
    {/if}
    <textarea
      class="grf-note-titre"
      rows="1"
      placeholder="Sans titre"
      aria-label="Titre"
      readonly={lecture}
      value={note.title}
      maxlength={300}
      oninput={(e) => griffon.modifierNote(id, { title: e.currentTarget.value.replace(/\n/g, ' ') })}
      onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); editeur?.focaliser() } }}
    ></textarea>
    <p class="grf-meta">Modifiée {quand(note.updated_at)}{note.tags.length ? ' · ' : ''}{#each note.tags as t, i (t)}{i ? ' ' : ''}<a class="grf-tag" href={hrefTag(t)}>#{t}</a>{/each}</p>
    {#await chargement}
      <p class="grf-meta">Chargement de l’éditeur…</p>
    {:then { default: Editeur }}
    {#key id}
      <Editeur
        bind:this={editeur}
        contenu={note.content}
        lectureSeule={lecture}
        onchange={(md) => griffon.modifierNote(id, { content: md })}
        existe={(t) => !!griffon.parTitre(t)}
        image={(s) => griffon.image(s)}
        {inclusion}
        {joindre}
        apercu={apercuLien}
        {titres}
        {tags}
      />
    {/key}
    {:catch}
      <p class="grf-meta" role="alert">L’éditeur n’a pas pu être chargé. Recharge la page.</p>
    {/await}
    {#if retro.length}
      <section class="grf-retro" aria-label="Notes qui mentionnent celle-ci">
        <h2>Mentionnée dans</h2>
        <ul>{#each retro as r (r.id)}<li><a href={hrefNote(r.id)}><Icon name="file" size={14} /><span class="truncate">{r.title || 'Sans titre'}</span></a></li>{/each}</ul>
      </section>
    {/if}
  </article>
{/if}
