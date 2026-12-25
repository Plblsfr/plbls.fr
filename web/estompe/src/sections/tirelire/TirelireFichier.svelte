<script lang="ts">
  import { Bouton, BoutonFichier, Icon } from '@plbls/ui-svelte'
  import { CONTROLES, messageRefus, raisonControle, type Issue } from './envoi'
  import { euros, instant, intervalle, pluriel } from './formats'

  let { issue, occupe = false, onretry, onfichiers }: { issue: Issue; occupe?: boolean; onretry?: () => void; onfichiers: (f: File[]) => void } = $props()

  const PAS_UN_RELEVE = ['not_a_pdf', 'unreadable_pdf', 'unknown_format', 'too_large']
</script>

{#if issue.status === 'imported'}
  <section class="tir-carte" aria-label="Fichier importé : {issue.file}">
    <div class="tir-fichier-tete">
      <div><span class="tir-fichier-nom">{issue.file}</span><span class="tir-note">{intervalle(issue.statement.from, issue.statement.to)} · {pluriel(issue.statement.operations, 'opération', 'opérations')}</span></div>
      <span class="tir-etq tir-etq--ok"><Icon name="ok" size={14} />Importé</span>
    </div>
  </section>
{:else if issue.status === 'already_imported'}
  <section class="tir-carte" aria-label="Fichier déjà importé : {issue.file}">
    <div class="tir-fichier-tete">
      <div><span class="tir-fichier-nom">{issue.file}</span><span class="tir-note">Déjà importé le {instant(issue.statement.imported_at)} · rien n’a été ajouté</span></div>
      <span class="tir-etq">Déjà importé</span>
    </div>
  </section>
{:else}
  {@const refus = issue.status === 'rejected' ? issue.error : null}
  <section class="tir-carte tir-carte--alerte" aria-label="{refus ? 'Fichier refusé' : 'Fichier non envoyé'} : {issue.file}">
    <div class="tir-fichier-tete">
      <div><span class="tir-fichier-nom">{issue.file}</span><span class="tir-note">Rien n’a été importé de ce fichier.</span></div>
      <span class="tir-etq tir-etq--danger"><Icon name="alerte" size={14} />{refus ? 'Refusé' : 'Non envoyé'}</span>
    </div>
    {#if issue.status === 'failed'}
      <p role="alert">{issue.message}</p>
    {:else if refus?.code === 'checks_failed'}
      <p role="alert"><span class="tir-fort">Le contrôle a échoué :</span> {raisonControle(refus)}</p>
      {#if refus.gaps?.length}
        <table class="tir-ctl">
          <thead><tr><th scope="col">Contrôle</th><th scope="col">Lu</th><th scope="col">Relevé</th><th scope="col">Écart</th></tr></thead>
          <tbody>
            {#each refus.gaps as g (g.check)}
              <tr><th scope="row">{CONTROLES[g.check] ?? g.check}</th><td>{euros(g.read)}</td><td>{euros(g.expected)}</td><td class="tir-fort">{g.read === g.expected ? '=' : `${g.read > g.expected ? '+' : ''}${euros(g.read - g.expected)}`}</td></tr>
            {/each}
          </tbody>
        </table>
      {/if}
      {#if refus.missing?.length}
        <p><span class="tir-fort">Introuvable sur le relevé :</span> {refus.missing.join(', ')}</p>
      {/if}
      {#if refus.unrecognized_lines?.length}
        <p class="tir-fort">{pluriel(refus.unrecognized_lines.length, 'ligne non reconnue', 'lignes non reconnues')}</p>
        <ol class="tir-inconnues" aria-label="Lignes non reconnues">
          {#each refus.unrecognized_lines as l, i (i)}<li><span>page {l.page}</span>{l.text}</li>{/each}
        </ol>
      {/if}
    {:else if refus}
      <p role="alert" class="tir-fort">{messageRefus(refus)}</p>
    {/if}
    {#if refus && PAS_UN_RELEVE.includes(refus.code)}
      <BoutonFichier accept="application/pdf,.pdf" multiple disabled={occupe} {onfichiers}>Choisir un autre fichier</BoutonFichier>
    {:else if onretry}<Bouton variante="contour" disabled={occupe} onclick={onretry}>Réessayer</Bouton>{/if}
  </section>
{/if}
