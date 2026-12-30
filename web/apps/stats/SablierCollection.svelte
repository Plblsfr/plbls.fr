<script lang="ts">
  import { Attente, Bouton, EtatVide, sansAccents, Segments } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { completerEntete } from '../../socle/lib/entete.svelte'
  import { garderPlace } from '../../socle/lib/place.svelte'
  import { router } from '../../socle/lib/route.svelte'
  import { pluriel } from './formats'
  import SablierMedaille from './SablierMedaille.svelte'
  import { sablier } from './sablier.svelte'
  import { collection, dateDeblocage, filtrerPieces, NOM_MATIERE, type FiltrePieces, type Piece } from './stats'

  const CHOIX: { valeur: FiltrePieces; label: string }[] = [{ valeur: 'debloques', label: 'Débloqués' }, { valeur: 'cours', label: 'En cours' }, { valeur: 'tous', label: 'Tous' }]
  onMount(() => { void sablier.ouvrirTrophees() })

  const q = $derived(router.parametre('q'))
  const vue = $derived(sablier.trophees ? collection(sablier.trophees) : null)
  const voir = $derived<FiltrePieces>(CHOIX.find((c) => c.valeur === router.parametre('voir'))?.valeur ?? (!q && vue?.debloques ? 'debloques' : 'tous'))
  const liste = $derived(vue ? filtrerPieces(vue.pieces, voir, sansAccents(q), sansAccents) : [])
  const caches = $derived(voir === 'tous' && !q ? (vue?.cachesRestants ?? 0) : 0)
  const matiere = (p: Piece) => (p.cache ? 'Caché, trouvé' : p.palier ? `${NOM_MATIERE[p.matiere]} · ${p.palier.toLowerCase()}` : NOM_MATIERE[p.matiere])
  const note = (p: Piece) => (p.pct !== null ? p.avancement : p.debloque ? `Débloqué ${dateDeblocage(p.debloque, sablier.aujourdhui)}` : '')

  completerEntete(() => ({ recherche: { label: 'Chercher un trophée', valeur: q, oninput: (v) => router.regler({ q: v, voir: '' }) } }))
</script>

<div class="film-page sab" use:garderPlace>
  <div class="sab-page">
    {#if !vue}
      <Attente titre="Les trophées ne s’affichent pas" erreur={sablier.erreur} reessayer={() => sablier.ouvrirTrophees()} texte="Lecture des trophées…" />
    {:else}
      <section class="sab-sec" aria-label="Trophées">
        <div class="sab-tete">
          <Segments class="sab-onglets" label="Trophées à voir" valeur={voir} onchange={(v) => router.regler({ voir: v })} options={CHOIX} />
          <p class="sab-note">{pluriel(vue.debloques, 'débloqué', 'débloqués')} sur {vue.total}</p>
        </div>
        {#if vue.debloques > 0 && voir === 'debloques'}
          <ul class="sab-ligne" aria-label="Médailles par matière">
            {#each vue.compte as c (c.matiere)}<li class="sab-etiquette"><i class="sab-point" data-matiere={c.matiere} aria-hidden="true"></i>{c.nom} · {c.n}</li>{/each}
          </ul>
        {/if}
        {#if liste.length || caches > 0}
          <ul class="sab-g sab-g-pieces">
            {#each liste as p (p.id)}
              <li class="sab-piece" data-trophee={p.key}>
                <SablierMedaille icone={p.icone} taille="g" matiere={p.matiere} anneau={{ pct: p.pct ?? 100, vers: p.vers }} nomAnneau={p.pct !== null ? `${p.nom}${p.palierVise > 1 ? `, palier ${p.palierVise}` : ''}` : ''} />
                <p class="sab-h3">{p.nom}</p>
                <p class="sab-mat" data-matiere={p.matiere}>{matiere(p)}</p>
                <p class="sab-note">{p.description}</p>
                {#if note(p)}<p class="sab-note sab-piece-note">{note(p)}</p>{/if}
              </li>
            {/each}
            {#if caches > 0}
              <li class="sab-piece sab-piece--cache" data-trophee="caches">
                <SablierMedaille icone="interro" taille="g" etat="cache" />
                <p class="sab-h3">{pluriel(caches, 'trophée caché', 'trophées cachés')}</p>
                <p class="sab-note">{caches >= 2 ? 'Ils se montrent seulement une fois débloqués.' : 'Il se montre seulement une fois débloqué.'}</p>
              </li>
            {/if}
          </ul>
        {:else if q}
          <EtatVide icone="cherche" texte="Aucun trophée ne correspond à « {q} »{voir === 'tous' ? '.' : ' ici.'}">
            {#snippet action()}{#if voir !== 'tous'}<Bouton variante="contour" onclick={() => router.regler({ voir: 'tous' })}>Chercher dans tous les trophées</Bouton>{/if}{/snippet}
          </EtatVide>
        {:else}
          <EtatVide icone="trophee" texte={voir === 'cours' ? 'Aucun trophée en cours : tu as tout débloqué.' : 'Pas encore de trophée débloqué. Le premier arrive dès ta première journée d’activité.'}>
            {#snippet action()}<Bouton variante="contour" onclick={() => router.regler({ voir: 'tous' })}>Voir tous les trophées</Bouton>{/snippet}
          </EtatVide>
        {/if}
      </section>
    {/if}
  </div>
</div>
