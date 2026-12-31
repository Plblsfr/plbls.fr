<script lang="ts">
  import { Alerte, Attente, Bouton, BoutonIcone, confirmer, EtatVide, Icon, pluriel } from '@plbls/ui-svelte'
  import { Lecture } from '$socle/lib/lecture.svelte'
  import { notify } from '$socle/lib/ui'
  import LogoService from '../../components/LogoService.svelte'
  import { requestAt } from '../../lib/api'
  import { hrefs } from '../../lib/route.svelte'

  interface Ecart { path: string[]; kind: 'added' | 'removed' | 'changed'; before: string[]; after: string[] }
  interface Compose { service: string; path: string; seen: string; changes: Ecart[]; lost: string[]; missing: string[] }
  interface Composes { composes: Compose[]; absent: string[]; pending: string[] }

  const liste = new Intl.ListFormat('fr')
  const lecture = new Lecture(() => requestAt<Composes>('', 'GET', '/api/composes'), 'Les composes n’ont pas pu être comparés.')
  const relire = lecture.lire
  void relire()

  let envoi = $state('')
  let { seul = '' }: { seul?: string } = $props()
  const composes = $derived((lecture.data?.composes ?? []).filter((c) => !seul || c.service === seul))
  const prets = $derived(composes.filter((c) => !c.missing.length))
  const lieu = (e: Ecart) => (e.path[0] === 'services' ? e.path.slice(1) : e.path).join(' › ')

  async function enregistrer(l: Compose[], cle: string) {
    const perdants = l.filter((c) => c.lost.length)
    const message = `${perdants.map((c) => `${c.service} : ${liste.format(c.lost)}`).join('\n')}\n\nUn service renommé perd son domaine, un volume renommé repart vide, un réseau retiré coupe l’accès aux services qui y sont.`
    if (perdants.length && !(await confirmer({ titre: 'Retirer ce qui n’est pas dans le dépôt ?', message, action: 'Retirer et enregistrer', annuler: 'Revenir', destructif: true }))) return
    envoi = cle
    try {
      await requestAt('', 'POST', '/api/composes', { seen: Object.fromEntries(l.map((c) => [c.service, c.seen])) })
      notify.ok('Enregistré dans Coolify, rien n’a redémarré')
    } catch (e) {
      notify.error(e, 'Rien n’a été confirmé. Vérifie la connexion, puis réessaie.')
    }
    await relire()
    envoi = ''
  }
</script>

<section class="ad-col" aria-label={seul ? 'Compose' : 'Composes'}>
  <div class="ad-rang">
    <h2 class="ad-h ad-grow">{seul ? 'Compose' : composes.length ? `${pluriel(composes.length, 'compose diffère', 'composes diffèrent')} du dépôt` : 'Composes'}</h2>
    {#if lecture.data}<BoutonIcone icone="actualise" label="Comparer à nouveau les composes" disabled={!!envoi} onclick={relire} />{/if}
    {#if prets.length > 1}<Bouton occupe={envoi === 'tous'} disabled={!!envoi} onclick={() => enregistrer(prets, 'tous')}>Enregistrer les {prets.length}</Bouton>{/if}
  </div>
  {#if !lecture.data}<Attente texte="Comparaison du dépôt et de Coolify…" erreur={lecture.erreur} reessayer={relire} />
  {:else}
    {#if lecture.erreur}<Alerte ton="attention" titre="Comparaison peut-être dépassée">{lecture.erreur}</Alerte>{/if}
    {#if lecture.data.pending.length && !seul}<Alerte ton="attention" titre="Enregistré, pas encore pris">Déploie {liste.format(lecture.data.pending)} pour que les changements s’appliquent.</Alerte>{/if}
    {#if composes.length}
      <ul class="ad-carte">
        {#each composes as c (c.service)}
          <li class="ligne">
            <details open={!!seul}>
              <summary><LogoService nom={c.service} /><span class="t"><b>{c.service}</b><small>{pluriel(c.changes.length, 'changement')}</small></span><Icon name="bas" size={18} /></summary>
              <dl>
                {#each c.changes as e (e.path.join(' '))}
                  <div>
                    <dt>{lieu(e)}{#if e.kind !== 'changed'}<small>{e.kind === 'added' ? 'ajouté' : 'retiré'}</small>{/if}</dt>
                    {#if e.before.length}<dd class="moins"><span class="v-sr">Dans Coolify : </span>{e.before.join('\n')}</dd>{/if}
                    {#if e.after.length}<dd class="plus"><span class="v-sr">Dans le dépôt : </span>{e.after.join('\n')}</dd>{/if}
                  </div>
                {/each}
              </dl>
            </details>
            <Bouton variante="contour" compact aria-label="Enregistrer le compose de {c.service}" occupe={envoi === c.service} disabled={!!envoi || !!c.missing.length} onclick={() => enregistrer([c], c.service)}>Enregistrer</Bouton>
            {#if c.missing.length}<p>À remplir d’abord dans <a href={hrefs.page('services', 'variables')}>Variables</a> : {liste.format(c.missing)}</p>{/if}
            {#if c.lost.length}<p>Disparaît : {liste.format(c.lost)}</p>{/if}
          </li>
        {/each}
      </ul>
    {:else}<EtatVide icone="ok">{seul ? 'Coolify a le même compose que le dépôt.' : 'Coolify a les mêmes composes que le dépôt.'}</EtatVide>{/if}
    {#if lecture.data.absent.length && !seul}<p class="ad-doux">Sans ressource du même nom dans Coolify, donc pas comparés : {liste.format(lecture.data.absent)}.</p>{/if}
  {/if}
</section>

<style>
  .ligne { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 0 14px; padding: 6px 18px; border-top: 1px solid var(--trait); }
  .ligne:first-child { border-top: 0; }
  .ligne > :global(.plbls-button) { margin-top: 8px; }
  details { min-width: 0; }
  details[open] { grid-column: 1 / -1; }
  details[open] ~ :global(.plbls-button) { grid-column: 2; margin: 0 0 8px; }
  summary { display: flex; align-items: center; gap: 12px; min-height: 52px; border-radius: 10px; list-style: none; cursor: pointer; }
  summary::-webkit-details-marker { display: none; }
  summary:focus-visible { outline: none; box-shadow: var(--anneau-in); }
  details[open] > summary > :global(.icon:last-child) { transform: rotate(180deg); }
  .t { display: flex; flex-direction: column; min-width: 0; overflow-wrap: anywhere; }
  .t b { font-weight: 600; }
  small { color: var(--gris); font-size: 14px; }
  p { grid-column: 1 / -1; padding-bottom: 8px; color: var(--attention); font-size: 14px; overflow-wrap: anywhere; }
  section > p { padding: 0; color: var(--gris); }
  dl { display: flex; flex-direction: column; gap: 12px; padding: 6px 0 14px; }
  dt { font-weight: 600; font-size: 14px; overflow-wrap: anywhere; }
  dt small { margin-left: 8px; font-weight: 400; }
  dd { margin-top: 4px; padding: 6px 10px; border-radius: 8px; background: var(--papier); font-family: var(--f-mono); font-size: 13px; white-space: pre-wrap; overflow-wrap: anywhere; }
  .moins { text-decoration: line-through; color: var(--gris); }
  .plus { box-shadow: inset 3px 0 0 #276b4a; }
</style>
