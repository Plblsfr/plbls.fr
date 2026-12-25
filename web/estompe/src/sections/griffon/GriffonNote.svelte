<script lang="ts">
  import { Attente, Icon, menuFrom, type MenuItem, BoutonIcone, Bouton, Alerte } from '@plbls/ui-svelte'
  import { onDestroy, untrack } from 'svelte'
  import { api } from '../../lib/api'
  import { platform } from '../../lib/platform'
  import { completerEntete } from '../../lib/entete.svelte'
  import { notify } from '../../lib/ui'
  import { FICHIER_MAX, TYPES_FICHIER } from './api'
  import { Dictee } from './dictee.svelte'
  import { apercu } from './format'
  import type GriffonEditeur from './GriffonEditeur.svelte'
  import GriffonPersonnes from './GriffonPersonnes.svelte'
  import { apresJet, jeter, recuperer } from './gestes.svelte'
  import { griffon } from './griffon.svelte'
  import { telecharger } from '../../lib/telechargements.svelte'
  import { router } from '../../lib/route.svelte'
  import { hrefNote, hrefTag, quand } from './vues'

  let { id, ondeplacer, onpartager }: { id: string; ondeplacer: () => void; onpartager: () => void } = $props()

  const note = $derived(griffon.notes[id])
  const lecture = $derived(!note || note.role === 'read' || !!note.deleted_at)
  const refus = $derived(griffon.refus[id])
  const retro = $derived(note ? griffon.retroliens(id) : [])
  const titres = $derived(griffon.liste.filter((n) => !n.deleted_at && n.id !== id && n.title).map((n) => n.title))

  let editeur = $state<ReturnType<typeof GriffonEditeur>>()
  let chargement = $state.raw(import('./GriffonEditeur.svelte'))
  async function rechargerEditeur() {
    const essai = import('./GriffonEditeur.svelte')
    await essai
    chargement = essai
  }
  const tags = $derived(griffon.tags.map((t) => t.tag))
  const dictee = new Dictee(() => platform.dictee)
  void dictee.verifier()
  const ouverte = untrack(() => id)
  onDestroy(() => { void dictee.arreter(); queueMicrotask(() => griffon.quitterVide(ouverte)) })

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
    void telecharger({ blob: new Blob([note.content], { type: 'text/plain;charset=utf-8' }), nom: `${(note.title || 'note').replace(/[\\/:*?"<>|]+/g, '-').slice(0, 120)}.txt` })
  }

  async function supprimer() {
    if (!note) return
    const dossier = note.folder_id
    if (await jeter(note)) apresJet(dossier)
  }

  completerEntete(() => ({ outils }))

  function menu(el: Element) {
    if (!note) return
    const items: MenuItem[] = [{ label: 'Enregistrer le texte', run: exporter }]
    if (!lecture) items.unshift({ label: 'Déplacer…', run: ondeplacer })
    if (note.role === 'owner' && !note.deleted_at) items.splice(1, 0, { label: 'Partager…', run: onpartager })
    if (!lecture) items.push({ label: 'Mettre à la corbeille', danger: true, sep: true, run: () => void supprimer() })
    menuFrom(el, items)
  }
</script>

{#snippet outils()}<BoutonIcone icone="more" label="Options de la note" aria-haspopup="menu" onclick={(e) => menu(e.currentTarget)} />{/snippet}

{#if note}
  <article class="grf-note" aria-label={note.title || 'Sans titre'}>
    {#if note.deleted_at}
      <Alerte icone="corbeille" class="grf-bandeau">
        Cette note est dans la corbeille depuis le {new Date(note.deleted_at).toLocaleDateString('fr-FR')}.
        {#snippet action()}{#if note.role === 'owner'}<Bouton compact onclick={() => recuperer(note)}><Icon name="retablis" size={14} />Restaurer</Bouton>{/if}{/snippet}
      </Alerte>
    {/if}
    {#if refus}
      <Alerte ton="danger" class="grf-bandeau">
        Tes derniers changements ne sont pas enregistrés : {refus.raison}
        <div class="grf-garder"><Bouton compact onclick={() => router.go(hrefNote(griffon.garderMonTexte(id)))}>Garder mon texte dans une nouvelle note</Bouton></div>
      </Alerte>
    {/if}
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
      value={note.title === 'Sans titre' ? '' : note.title}
      maxlength={300}
      oninput={(e) => griffon.modifierNote(id, { title: e.currentTarget.value.replace(/\n/g, ' ') })}
      onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); editeur?.focaliser() } }}
    ></textarea>
    <p class="grf-meta">Modifiée {quand(note.updated_at)}{note.tags.length ? ' · ' : ''}{#each note.tags as t, i (t)}{i ? ' ' : ''}<a class="grf-tag" href={hrefTag(t)}>#{t}</a>{/each}
      {#if dictee.disponible && !lecture}<Bouton variante="contour" compact class={dictee.actif ? 'grf-micro grf-enregistre' : 'grf-micro'} icone={dictee.actif ? 'micoff' : 'mic'} aria-pressed={dictee.actif} title={dictee.actif ? undefined : 'La voix est transcrite sur cet appareil'} onclick={basculerDictee}>{dictee.actif ? 'Arrêter la dictée' : 'Dicter'}</Bouton>{/if}
    </p>
    {#if !note.deleted_at}<GriffonPersonnes genre="note" {id} role={note.role} {onpartager} />{/if}
    {#await chargement}
      <Attente texte="Ouverture de la note…" reessayer={rechargerEditeur} />
    {:then { default: Editeur }}
    {#key id}
      <Editeur
        bind:this={editeur}
        contenu={note.content}
        lectureSeule={lecture}
        onchange={(md) => griffon.modifierNote(id, { content: md })}
        existe={(t) => !!griffon.parTitre(t)}
        image={(s) => griffon.image(s)}
        fichier={(s) => griffon.fichier(s)}
        {inclusion}
        {joindre}
        apercu={apercuLien}
        {titres}
        {tags}
      />
    {/key}
    {:catch}
      <Attente erreur="Cette note n’a pas pu s’ouvrir. Vérifie ta connexion." reessayer={rechargerEditeur} />
    {/await}
    {#if retro.length}
      <section class="grf-retro" aria-label="Notes qui mentionnent celle-ci">
        <h2>Mentionnée dans</h2>
        <ul>{#each retro as r (r.id)}<li><a href={hrefNote(r.id)}><Icon name="file" size={14} /><span class="v-ell">{r.title || 'Sans titre'}</span></a></li>{/each}</ul>
      </section>
    {/if}
  </article>
{/if}
