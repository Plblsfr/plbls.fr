<script lang="ts">
  import { BarreActions, confirmer, Icon, Alerte, Interrupteur, Segments, Bouton, menuFrom } from '@plbls/ui-svelte'
  import { tick, untrack } from 'svelte'
  import NoteVersion from './NoteVersion.svelte'
  import Bienvenue from './Bienvenue.svelte'
  import BrouillonRepris from '../../../../socle/components/BrouillonRepris.svelte'
  import { Saisie } from '../../../../socle/lib/saisies.svelte'
  import { curseurAuDepart } from '../../../../socle/lib/curseur-depart'
  import { api } from '../../../../apps/estompe/lib/api'
  import {
    ETAPES_MAX, ETIQUETTES, ILLUSTRATION_DEFAUT, RUBRIQUES, UNE_MAX, etapeVide, illustrationValide, type Brouillon, type LigneEdition, type Rubrique,
    alertesLigne, dateNote, depuisBrouillon, importerNote, ligneVide, nouvelId, parSujet, titreNote, versBrouillon,
  } from '../../../../apps/estompe/lib/nouveautes.svelte'
  import { messageOf } from '../../../../socle/lib/ui'
  import type { ChangelogEntry } from '../../../../apps/estompe/lib/types'

  let { note, sujets, onfermer, onchange }: {
    note: ChangelogEntry | null; sujets: string[]; onfermer: () => void; onchange: () => Promise<void>
  } = $props()

  const initial = (): Brouillon => (note ? versBrouillon(note) : versBrouillon({ version: __APP_VERSION__ }))
  const saisie = new Saisie<Brouillon>(untrack(() => `note:${note?.id ?? 'nouvelle'}`), untrack(initial))
  $effect(() => saisie.garder())
  const b = $derived(saisie.valeur)
  let id = $state<string | null>(untrack(() => note?.id ?? null))
  let publiee = $state<string | null>(untrack(() => note?.published_at ?? null))
  let busy = $state(false)
  let info = $state('')
  let importOuvert = $state(false)
  let aImporter = $state('')
  let erreurImport = $state('')
  let echec = $state('')
  let format = $state<'telephone' | 'bureau'>('telephone')
  let vue = $state<'note' | 'bienvenue'>('note')

  const contenu = $derived(depuisBrouillon(b))
  const apercu = $derived({ ...contenu, published_at: publiee })
  const nbLignes = $derived(contenu.new.length + contenu.improvements.length + contenu.fixes.length)
  const illustrationOk = $derived(illustrationValide(b.illustration))
  const complete = $derived(!!(contenu.version || contenu.title) && !!(contenu.intro || contenu.highlights.length || nbLignes) && illustrationOk)
  const avecBienvenue = $derived(contenu.welcome.length > 0)
  const alertes = $derived(new Map(b.lignes.map((l) => [l.id, alertesLigne(l.texte)])))
  const nbAlertes = $derived([...alertes.values()].filter((a) => a.length).length)
  const nbTuiles = $derived(parSujet(contenu).length)

  const focaliser = async (cible: string) => { await tick(); document.getElementById(cible)?.focus() }

  function ajouterLigne(apres?: LigneEdition) {
    const l = ligneVide(apres?.rubrique, apres?.sujet)
    const i = apres ? b.lignes.indexOf(apres) + 1 : b.lignes.length
    b.lignes.splice(i, 0, l)
    void focaliser(`ed-texte-${l.id}`)
  }
  function deplacer(i: number, sens: -1 | 1) {
    const j = i + sens
    if (j < 0 || j >= b.lignes.length) return
    ;[b.lignes[i], b.lignes[j]] = [b.lignes[j], b.lignes[i]]
  }
  function retirer(i: number) {
    b.lignes.splice(i, 1)
    if (!b.lignes.length) b.lignes.push(ligneVide())
  }
  function mettreALaUne(i: number) {
    if (b.une.length >= UNE_MAX) return
    const [l] = b.lignes.splice(i, 1)
    const u = { id: nouvelId(), titre: l.texte.trim(), texte: '' }
    b.une.push(u)
    if (!b.lignes.length) b.lignes.push(ligneVide())
    void focaliser(`ed-une-texte-${u.id}`)
  }
  function ajouterUne() {
    const u = { id: nouvelId(), titre: '', texte: '' }
    b.une.push(u)
    void focaliser(`ed-une-titre-${u.id}`)
  }

  function importer() {
    erreurImport = ''
    try {
      const n = importerNote(aImporter)
      saisie.valeur = { ...n, version: n.version || b.version }
      importOuvert = false
      aImporter = ''
      info = 'Texte importé : relis puis enregistre.'
    } catch (e) { erreurImport = e instanceof Error ? e.message : String(e) }
  }

  async function enregistrer(published: boolean) {
    if (busy) return
    if (published && !publiee && !(await confirmer({ titre: 'Publier la note', message: `Publier « ${titreNote(apercu)} » ? Elle s'affichera aussitôt chez tous les utilisateurs.`, action: 'Publier' }))) return
    if (!published && publiee && !(await confirmer({ titre: 'Repasser en brouillon', message: 'Cette note disparaîtra chez tout le monde.', action: 'Repasser en brouillon', destructif: true }))) return
    busy = true
    echec = ''
    const avant = publiee
    try {
      const corps = { ...contenu, published }
      const n = id ? await api.updateChangelog(id, corps) : await api.createChangelog(corps)
      id = n.id
      publiee = n.published_at
      saisie.enregistree(`note:${n.id}`)
      info = n.published_at ? (avant ? 'Note enregistrée' : 'Note publiée') : 'Brouillon enregistré'
      await onchange()
    } catch (e) { info = ''; echec = messageOf(e, 'La note n’a pas été enregistrée. Ton texte est gardé, réessaie.') } finally { busy = false }
  }

  async function supprimer() {
    if (!id || busy) return
    if (!(await confirmer({ titre: 'Supprimer la note', message: `Supprimer définitivement « ${titreNote(apercu)} » ?${publiee ? ' Elle disparaîtra chez tous les utilisateurs.' : ''}`, action: 'Supprimer', destructif: true }))) return
    busy = true
    try {
      await api.deleteChangelog(id)
      saisie.abandonner()
      await onchange()
      onfermer()
    } catch (e) { info = ''; echec = messageOf(e, 'La note n’a pas été supprimée. Réessaie.') } finally { busy = false }
  }

  const basculerImport = () => { importOuvert = !importOuvert; erreurImport = '' }
  const menuNote = (e: MouseEvent) => menuFrom(e.currentTarget as Element, [{ label: 'Importer un texte', run: basculerImport }])
  const menuLigne = (e: MouseEvent, l: LigneEdition, i: number) => menuFrom(e.currentTarget as Element, [
    ...(b.une.length < UNE_MAX && l.texte.trim() ? [{ label: 'Mettre à la une', run: () => mettreALaUne(i) }] : []),
    ...(i > 0 ? [{ label: 'Monter', run: () => deplacer(i, -1) }] : []),
    ...(i < b.lignes.length - 1 ? [{ label: 'Descendre', run: () => deplacer(i, 1) }] : []),
    { label: 'Supprimer la ligne', run: () => retirer(i), danger: true, sep: true },
  ])
</script>

<div class="ed">
  <header class="ed-barre">
    <button class="plbls-button plbls-button--compact plbls-button--discret" onclick={onfermer}>‹ Toutes les notes</button>
    <h2 class="ed-nom">{titreNote(contenu)}</h2>
    <span class="v-tag ed-etat" class:ok={!!publiee}>{publiee ? `publiée le ${dateNote(publiee)}` : 'brouillon'}</span>
    <span class="grow"></span>
    <button class="plbls-button plbls-button--compact plbls-button--contour ed-large" aria-expanded={importOuvert} onclick={basculerImport}>Importer un texte</button>
    <button class="plbls-button plbls-button--compact plbls-button--contour ed-etroit" aria-haspopup="menu" onclick={menuNote}>Actions</button>
  </header>

  {#if saisie.repris}<BrouillonRepris onabandonner={() => saisie.abandonner()} />{/if}
  {#if info}<Alerte ton="ok">{info}</Alerte>{/if}

  {#if importOuvert}
    <section class="v-card ed-carte" aria-label="Importer un texte">
      <div class="plbls-field">
        <label class="plbls-field__label" for="ed-import">Texte à importer</label>
        <textarea id="ed-import" class="plbls-input plbls-textarea v-mono" rows="10" bind:value={aImporter} placeholder={'# Plbls 1.1.0 — Titre\nIntroduction en une ou deux phrases.\nAttention : avertissement éventuel.\n\n## À la une\n- Titre : description\n\n## Nouveautés\n- Entracte : …\n\n## Améliorations\n- …\n\n## Corrections\n- Voyages : …'}></textarea>
      </div>
      <p class="v-note">Colle ici le texte préparé pour cette version. Il remplace le contenu de l’éditeur, rien n’est enregistré avant que tu le demandes.</p>
      {#if erreurImport}<Alerte ton="danger">{erreurImport}</Alerte>{/if}
      <div class="ed-actions">
        <span class="grow"></span>
        <button class="plbls-button plbls-button--compact plbls-button--discret" onclick={() => (importOuvert = false)}>Annuler</button>
        <button class="plbls-button plbls-button--compact" disabled={!aImporter.trim()} onclick={importer}>Remplacer le contenu</button>
      </div>
    </section>
  {/if}

  <div class="ed-grille">
    <div class="ed-colonne">
      <section class="v-card ed-carte" aria-label="En-tête">
        <div class="ed-ligne-champs">
          <div class="plbls-field ed-version"><label class="plbls-field__label" for="ed-version">Version</label><input id="ed-version" class="plbls-input v-mono" bind:value={b.version} maxlength="32" placeholder="0.166.0" /></div>
          <div class="plbls-field grow"><label class="plbls-field__label" for="ed-titre">Titre (facultatif)</label><input id="ed-titre" class="plbls-input" bind:value={b.title} maxlength="120" placeholder="Plbls {b.version || '…'}" {@attach curseurAuDepart} /></div>
        </div>
        <div class="plbls-field"><label class="plbls-field__label" for="ed-intro">Introduction <span class="v-note">· {b.intro.length} / 1000</span></label><textarea id="ed-intro" class="plbls-input plbls-textarea" rows="2" bind:value={b.intro} maxlength="1000"></textarea></div>
        <div class="plbls-field"><label class="plbls-field__label" for="ed-avert">Avertissement (facultatif)</label><input id="ed-avert" class="plbls-input ed-avert" class:rempli={!!b.warning.trim()} bind:value={b.warning} maxlength="300" placeholder="À savoir avant tout, par exemple une donnée perdue" /></div>
      </section>

      <section class="v-card ed-carte" aria-labelledby="ed-une-t">
        <h3 class="ed-t" id="ed-une-t">À la une <span class="v-note">{b.une.length} / {UNE_MAX}</span></h3>
        <div class="ed-une">
          {#each b.une as u, i (u.id)}
            <div class="ed-une-carte" style="--t: var(--av-{[1, 5, 3][i % 3]}); --t-encre: var(--av-{[1, 5, 3][i % 3]}-t)">
              <input id="ed-une-titre-{u.id}" class="plbls-input" aria-label="Titre de l'élément à la une {i + 1}" bind:value={u.titre} maxlength="80" placeholder="Titre" />
              <textarea id="ed-une-texte-{u.id}" class="plbls-input plbls-textarea" aria-label="Description de l'élément à la une {i + 1}" rows="2" bind:value={u.texte} placeholder="Description"></textarea>
              <button class="plbls-button plbls-button--compact plbls-button--discret" onclick={() => b.une.splice(i, 1)}>Retirer</button>
            </div>
          {/each}
          {#if b.une.length < UNE_MAX}
            <button class="ed-une-ajout" onclick={ajouterUne}><Icon name="plus" size={18} />Ajouter un élément à la une</button>
          {/if}
        </div>
      </section>

      <section class="v-card ed-carte ed-carte-lignes" aria-labelledby="ed-lignes-t">
        <h3 class="ed-t" id="ed-lignes-t">Lignes <span class="v-note">{nbLignes} · {nbTuiles} tuile{nbTuiles > 1 ? 's' : ''}</span></h3>
        <datalist id="ed-sujets">{#each sujets as s (s)}<option value={s}></option>{/each}</datalist>
        <ol class="ed-lignes">
          {#each b.lignes as l, i (l.id)}
            {@const a = alertes.get(l.id) ?? []}
            <li class="ed-l">
              <Segments class="ed-type" mode="radios" label="Type de la ligne {i + 1}" valeur={l.rubrique} onchange={(r) => (l.rubrique = r)} options={RUBRIQUES.map((r) => ({ valeur: r.cle as Rubrique, label: ETIQUETTES[r.cle] }))} />
              <input class="plbls-input ed-sujet" list="ed-sujets" aria-label="Sujet de la ligne {i + 1}" bind:value={l.sujet} maxlength="24" placeholder="Général" />
              <textarea id="ed-texte-{l.id}" class="plbls-input plbls-textarea ed-texte" rows="1" class:alerte={a.length > 0} aria-label="Texte de la ligne {i + 1}" value={l.texte} placeholder="Ce qui change pour l’utilisateur"
                oninput={(e) => (l.texte = e.currentTarget.value.replace(/\s*\n\s*/g, ' '))}
                onkeydown={(e) => { if (e.key === 'Enter' && !e.isComposing) { e.preventDefault(); ajouterLigne(l) } }}></textarea>
              <div class="ed-outils">
                <button class="ed-ib" aria-label="Mettre la ligne {i + 1} à la une" title="Mettre à la une" disabled={b.une.length >= UNE_MAX || !l.texte.trim()} onclick={() => mettreALaUne(i)}><Icon name="etincelle" size={16} /></button>
                <button class="ed-ib" aria-label="Monter la ligne {i + 1}" title="Monter" disabled={i === 0} onclick={() => deplacer(i, -1)}><Icon name="up" size={16} /></button>
                <button class="ed-ib" aria-label="Descendre la ligne {i + 1}" title="Descendre" disabled={i === b.lignes.length - 1} onclick={() => deplacer(i, 1)}><Icon name="bas" size={16} /></button>
                <button class="ed-ib" aria-label="Supprimer la ligne {i + 1}" title="Supprimer la ligne" onclick={() => retirer(i)}><Icon name="x" size={16} /></button>
              </div>
              <div class="ed-menu"><Bouton variante="contour" compact aria-haspopup="menu" aria-label="Actions sur la ligne {i + 1}" onclick={(e: MouseEvent) => menuLigne(e, l, i)}>Actions</Bouton></div>
              {#if a.length}<p class="ed-alerte">{a.join(' · ')}</p>{/if}
            </li>
          {/each}
        </ol>
        <div class="ed-actions">
          <button class="plbls-button plbls-button--compact plbls-button--contour" onclick={() => ajouterLigne(b.lignes.at(-1))}><Icon name="plus" size={16} />Ajouter une ligne</button>
          <span class="v-note">Entrée : ligne suivante, même type et même sujet. Sans sujet, la ligne va dans « Général ».</span>
        </div>
      </section>

      <section class="v-card ed-carte" aria-labelledby="ed-pres-t">
        <h3 class="ed-t" id="ed-pres-t">Présentation</h3>
        <div class="plbls-field">
          <span class="plbls-field__label">Style de la note</span>
          <Segments label="Style de la note" mode="radios" bind:valeur={b.style} options={[{ valeur: 'standard', label: 'Standard' }, { valeur: 'majeure', label: 'Majeure' }]} />
          <span class="v-note">Majeure : en-tête bleu nuit, grand chiffre, illustration et éléments à la une numérotés. Pour les versions majeures.</span>
        </div>
        {#if b.style === 'majeure'}
          <div class="plbls-field ed-version"><label class="plbls-field__label" for="ed-chiffre">Grand chiffre</label><input id="ed-chiffre" class="plbls-input" bind:value={b.big_number} maxlength="12" placeholder="1.0" /></div>
          <div class="plbls-field">
            <div class="ed-ligne-champs ed-illu-t">
              <label class="plbls-field__label grow" for="ed-illu">Illustration de l'en-tête (SVG) <span class="v-note">· vide : loup et montagne</span></label>
              <button class="plbls-button plbls-button--compact plbls-button--discret" disabled={!b.illustration.trim()} onclick={() => (b.illustration = '')}>Rétablir loup et montagne</button>
              <button class="plbls-button plbls-button--compact plbls-button--discret" disabled={!!b.illustration.trim()} onclick={() => (b.illustration = ILLUSTRATION_DEFAUT)}>Partir du dessin par défaut</button>
            </div>
            <textarea id="ed-illu" class="plbls-input plbls-textarea v-mono ed-code" class:alerte={!illustrationOk} rows="8" spellcheck="false" bind:value={b.illustration} placeholder={'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 420 230">…</svg>'}></textarea>
            <span class="v-note" class:ed-erreur={!illustrationOk}>{illustrationOk ? "Affichée comme une image : aucun script ni lien externe n'est exécuté. Reprise sur l'écran de bienvenue." : 'Un SVG est attendu (commence par <svg), sans <script> ni <foreignObject>, 60 000 caractères au plus.'}</span>
          </div>
        {/if}
        <Interrupteur bind:checked={b.bienvenue} onchange={(c) => { if (c && !b.etapes.length) b.etapes.push(etapeVide()) }}>Écran de bienvenue <span class="v-note">· montré une fois à chacun, à l'ouverture de l'app tant que la note n'est pas lue</span></Interrupteur>
        {#if b.bienvenue}
          <ol class="ed-etapes">
            {#each b.etapes as e, i (e.id)}
              <li class="ed-etape">
                <span class="v-mono ed-etape-n">{i + 1}</span>
                <div class="ed-etape-c">
                  <input class="plbls-input" aria-label="Titre de l'étape {i + 1}" bind:value={e.titre} maxlength="80" placeholder="Bienvenue sur Plbls 1.0" />
                  <textarea class="plbls-input plbls-textarea" aria-label="Texte de l'étape {i + 1}" rows="2" bind:value={e.texte} maxlength="300"></textarea>
                </div>
                <button class="ed-ib" aria-label="Supprimer l'étape {i + 1}" onclick={() => b.etapes.splice(i, 1)}><Icon name="x" size={16} /></button>
              </li>
            {/each}
          </ol>
          <div class="ed-actions">
            <button class="plbls-button plbls-button--compact plbls-button--contour" disabled={b.etapes.length >= ETAPES_MAX} onclick={() => b.etapes.push(etapeVide())}><Icon name="plus" size={16} />Ajouter une étape</button>
            <span class="v-note">{b.etapes.length} / {ETAPES_MAX} · la dernière mène à la note</span>
          </div>
        {/if}
      </section>

      {#if id}
        <div class="ed-actions"><button class="plbls-button plbls-button--compact plbls-button--discret ed-dgr" disabled={busy} onclick={supprimer}>Supprimer la note</button></div>
      {/if}
    </div>

    <aside class="ed-cote" aria-label="Aperçu">
      <div class="ed-cote-t">
        <h3 class="v-eyebrow">Aperçu en direct</h3>
        <Segments mode="radios" label="Format de l'aperçu" bind:valeur={format} options={[{ valeur: 'telephone', label: 'Téléphone' }, { valeur: 'bureau', label: 'Ordinateur' }]} />
      </div>
      {#if avecBienvenue}<Segments label="Aperçu affiché" mode="onglets" apparence="onglets" bind:valeur={vue} options={[{ valeur: 'note', label: 'Note' }, { valeur: 'bienvenue', label: 'Écran de bienvenue' }]} />{/if}
      <div class="ed-ecran" class:telephone={format === 'telephone'}>
        {#if avecBienvenue && vue === 'bienvenue'}
          <Bienvenue apercu note={contenu} onfermer={() => (vue = 'note')} onnote={() => (vue = 'note')} />
        {:else}
          <NoteVersion note={apercu} />
        {/if}
      </div>
      <section class="ed-verif" aria-label="Avant de publier">
        <b>Avant de publier</b>
        <span class:ok={!!(contenu.version || contenu.title)}>{contenu.version || contenu.title ? '✓' : '•'} Une version ou un titre</span>
        <span class:ok={!!(contenu.intro || contenu.highlights.length || nbLignes)}>{contenu.intro || contenu.highlights.length || nbLignes ? '✓' : '•'} Une introduction ou au moins une ligne</span>
        {#if !illustrationOk}<span>• Illustration à corriger</span>{/if}
        <span class:ok={nbAlertes === 0}>{nbAlertes === 0 ? '✓ Aucune ligne à reformuler' : `• ${nbAlertes} ligne${nbAlertes > 1 ? 's' : ''} à reformuler`}</span>
      </section>
    </aside>
  </div>

  <BarreActions message={complete ? '' : 'Il faut une version ou un titre, et une introduction ou une ligne.'}>
    {#if echec}<div class="ed-echec"><Alerte ton="danger">{echec}</Alerte></div>{/if}
    {#if publiee}
      <Bouton variante="contour" disabled={busy || !complete} onclick={() => enregistrer(false)}>Repasser en brouillon</Bouton>
      <Bouton disabled={busy || !complete} onclick={() => enregistrer(true)}>Enregistrer</Bouton>
    {:else}
      <Bouton variante="contour" disabled={busy || !complete} onclick={() => enregistrer(false)}>Enregistrer le brouillon</Bouton>
      <Bouton disabled={busy || !complete} onclick={() => enregistrer(true)}><Icon name="etincelle" size={16} />Publier</Bouton>
    {/if}
  </BarreActions>
</div>

<style>
  .ed { display: flex; flex-direction: column; gap: 14px; min-width: 0; }
  .ed-echec { flex: 1 1 100%; }
  .ed-barre { position: sticky; top: -24px; z-index: 2; display: flex; align-items: center; gap: 8px; flex-wrap: wrap; margin-top: -24px; padding: 24px 0 10px; background: var(--papier); }
  .ed-etroit, .ed-menu { display: none; }
  .ed-nom { margin: 0; font-family: var(--f-titre); font-size: 20px; font-weight: 800; letter-spacing: -0.02em; overflow-wrap: anywhere; }
  .ed-grille { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 420px); gap: 20px; align-items: start; }
  .ed-colonne { display: flex; flex-direction: column; gap: 14px; min-width: 0; }
  .ed-carte { display: flex; flex-direction: column; gap: 12px; min-width: 0; }
  .ed-carte p { margin: 0; }
  .ed-t { display: flex; align-items: baseline; gap: 8px; margin: 0; font-family: var(--f-titre); font-size: 16px; font-weight: 700; }
  .ed-ligne-champs { display: flex; gap: 10px; flex-wrap: wrap; }
  .ed-version { width: 9rem; }
  .ed-avert.rempli { background: var(--attention-fond); border-color: var(--attention); }
  .ed-actions { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .ed-dgr { color: var(--danger); }
  .ed-illu-t { align-items: center; }
  .ed-code { font-size: 12px; line-height: 1.5; white-space: pre; }
  .ed-code.alerte { border-color: var(--danger); }
  .ed-erreur { color: var(--danger); }
  .ed-etapes { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
  .ed-etape { display: grid; grid-template-columns: 24px minmax(0, 1fr) auto; gap: 8px; align-items: start; padding: 10px; border-radius: var(--r); background: var(--papier-2); }
  .ed-etape-n { padding-top: 10px; color: var(--gris); text-align: center; }
  .ed-etape-c { display: flex; flex-direction: column; gap: 6px; min-width: 0; }
  .ed-etape-c input { font-weight: 700; }
  textarea { resize: vertical; }

  .ed-une { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 13rem), 1fr)); gap: 10px; }
  .ed-une-carte { display: flex; flex-direction: column; gap: 6px; padding: 12px; border-radius: var(--r); background: var(--t); color: var(--t-encre); }
  .ed-une-carte input { font-weight: 700; }
  .ed-une-carte button { align-self: flex-end; color: inherit; }
  .ed-une-ajout { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 6px; min-height: 120px; border: 1.5px dashed var(--trait-fort); border-radius: var(--r); background: none; color: var(--gris); font: inherit; font-size: 14px; cursor: pointer; }
  .ed-une-ajout:hover { background: var(--surface-2); color: var(--encre); }

  .ed-lignes { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
  .ed-carte-lignes { container-type: inline-size; }
  .ed-l { display: grid; grid-template-columns: auto 8.5rem minmax(0, 1fr) auto; gap: 8px; align-items: center; }
  .ed-l > :global(.ed-type > button) { min-height: max(30px, var(--cible)); padding-inline: 10px; }
  .ed-l > :global(.ed-type > button:nth-child(1)[aria-checked='true']) { background: var(--rose-doux); color: var(--rose-texte); }
  .ed-l > :global(.ed-type > button:nth-child(2)[aria-checked='true']) { background: var(--info-fond); color: var(--info); }
  .ed-l > :global(.ed-type > button:nth-child(3)[aria-checked='true']) { background: var(--ok-fond); color: var(--ok); }
  .ed-texte { width: 100%; min-width: 0; min-height: 36px; field-sizing: content; resize: none; }
  @supports not (field-sizing: content) { .ed-texte { min-height: 4.5em; } }
  .ed-texte.alerte { border-color: var(--attention); }
  .ed-outils { display: flex; gap: 2px; }
  .ed-ib { display: grid; place-items: center; width: 34px; height: 34px; border: 0; border-radius: var(--r-s); background: none; color: var(--gris); cursor: pointer; }
  .ed-ib:hover:not(:disabled) { background: var(--papier-2); color: var(--encre); }
  .ed-ib:disabled { opacity: 0.35; cursor: default; }
  .ed-alerte { grid-column: 3 / -1; margin: -2px 0 0; color: var(--attention); font-size: 14px; }

  .ed-cote { position: sticky; top: 64px; display: flex; flex-direction: column; gap: 12px; min-width: 0; max-height: calc(100vh - 80px); }
  .ed-cote-t { display: flex; align-items: center; gap: 8px; }
  .ed-cote-t h3 { flex: 1; margin: 0; font-weight: 400; }
  .ed-ecran { overflow: auto; padding: 14px; border-radius: var(--r-l); background: var(--papier-2); min-height: 0; }
  .ed-ecran.telephone { align-self: center; width: 360px; max-width: 100%; box-sizing: border-box; border-radius: 32px; box-shadow: 0 0 0 6px var(--dock-fond); }
  .ed-verif { display: flex; flex-direction: column; gap: 4px; padding: 12px 14px; border-radius: var(--r); background: var(--surface); box-shadow: var(--o1); color: var(--attention); font-size: 14px; }
  .ed-verif b { color: var(--encre); }
  .ed-verif .ok { color: var(--ok); }

  @media (max-width: 1100px) {
    .ed-grille { grid-template-columns: minmax(0, 1fr); }
    .ed-cote { position: static; max-height: none; }
  }
  @container (max-width: 800px) {
    .ed-l { grid-template-columns: auto minmax(0, 1fr) auto; padding-bottom: 10px; border-bottom: 1px solid var(--trait); }
    .ed-texte { grid-column: 1 / -1; grid-row: 2; }
    .ed-outils { grid-column: 3; grid-row: 1; }
    .ed-alerte { grid-column: 1 / -1; }
  }
  @container (max-width: 520px) {
    .ed-l { grid-template-columns: minmax(0, 1fr) auto; }
    .ed-l > :global(.ed-type) { grid-column: 1; grid-row: 1; justify-self: start; }
    .ed-outils { grid-column: 2; }
    .ed-l > .ed-sujet { grid-column: 1; grid-row: 2; }
    .ed-texte { grid-row: 3; }
    .ed-menu { grid-column: 2; grid-row: 2; }
  }
  @media (max-width: 720px) {
    .ed-barre { position: static; margin-top: 0; padding: 0; }
    .ed-etat, .ed-large, .ed-outils { display: none; }
    .ed-etroit { display: inline-flex; }
    .ed-menu { display: block; }
    .ed-nom { flex: 1 1 100%; order: 3; }
  }
</style>
