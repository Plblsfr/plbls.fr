<script lang="ts">
  import { Alerte, Attente, Bouton, BoutonIcone, ChampRecherche, confirmer, EtatVide, Icon, type IconName, Loader, pluriel } from '@plbls/ui-svelte'
  import type { Snippet } from 'svelte'
  import { notify } from '$socle/lib/ui'
  import LogoService from '../components/LogoService.svelte'
  import { hrefs, router } from '../lib/route.svelte'
  import Ajout from '../sections/variables/Ajout.svelte'
  import Case from '../sections/variables/Case.svelte'
  import { etat } from '../sections/variables/etat.svelte'
  import SiteTiers from '../sections/variables/SiteTiers.svelte'
  import { age, aRemplir, cleGroupe, correspond, doublons, duree, enRetard, type Entree, faitPerdre, garderSeparees, lisible, partager, prefixe, type Site } from '../sections/variables/variables'
  import '../sections/variables/variables.css'

  const liste = new Intl.ListFormat('fr')

  let { seul = '' }: { seul?: string } = $props()
  let q = $state('')
  let ajout = $state<string | null>(null)
  let siteOuvert = $state.raw<Site | 'neuf' | null>(null)

  void etat.ouvrir()

  const mots = $derived(q.trim().toLowerCase().split(/\s+/).filter(Boolean))
  const d = $derived(etat.donnees)
  const toutes = $derived(etat.entrees)
  const ouverteDans = (bloc: string, e: Entree) => etat.ouverte === `${bloc} ${e.nom}`
  const vues = $derived(toutes.filter((e) => correspond(e, mots)))
  const base = (e: Entree) => (e.origine.length ? e.origine : e.services)
  const rang = (e: Entree) => (e.vars.some((v) => !v.filled && !v.optional) ? 0 : !e.vars.some((v) => v.filled) ? 4 : e.secret ? 3 : /_URL$/.test(e.nom) ? 2 : 1)
  const ranger = (l: Entree[]) => l.toSorted((a, b) => rang(a) - rang(b) || a.nom.localeCompare(b.nom))
  const remplir = $derived(ranger(toutes.filter((e) => ouverteDans('remplir', e) || (aRemplir(e) && correspond(e, mots)))))
  const renouveler = $derived(d ? toutes.filter((e) => ouverteDans('renouveler', e) || (enRetard(e, d.rotations, Date.now()) && correspond(e, mots))).toSorted((a, b) => (age(b, Date.now()) ?? 0) / (duree(b, d.rotations) || 1) - (age(a, Date.now()) ?? 0) / (duree(a, d.rotations) || 1)) : [])
  const doubles = $derived(d ? doublons(toutes, d.groups).filter((g) => g.entrees.some((e) => correspond(e, mots))) : [])
  const refuses = $derived(d?.groups.filter((g) => !g.shared) ?? [])
  const partagees = $derived(ranger(vues.filter((e) => base(e).length > 1)))
  const sites = $derived(d?.sites.filter((s) => s === siteOuvert || mots.every((m) => `${s.name} ${s.url} ${s.keys.join(' ')}`.toLowerCase().includes(m))) ?? [])
  const services = $derived((d?.services ?? []).filter((s) => !seul || s.name === seul).map((s) => {
    const siennes = toutes.filter((e) => base(e).includes(s.name) || e.services.includes(s.name))
    const seules = siennes.filter((e) => base(e).length < 2)
    const visibles = siennes.filter((e) => ouverteDans(s.name, e) || (correspond(e, mots, s.name) && (!mots.length || base(e).length < 2 || mots.some((m) => s.name.includes(m)))))
    return { ...s, prefixe: prefixe(s.name, seules.map((e) => e.nom)), seules: ranger(visibles.filter((e) => base(e).length < 2)), communes: ranger(visibles.filter((e) => base(e).length > 1)) }
  }).filter((s) => !mots.length || s.seules.length + s.communes.length || ajout === s.name))
  const rien = $derived(mots.length > 0 && !remplir.length && !renouveler.length && !doubles.length && !partagees.length && !sites.length && !services.length)
  const perdantes = $derived(toutes.filter(faitPerdre))

  const sommaire = $derived<{ nom: string; compte: number; icone?: IconName; urgent?: boolean }[]>([
    ...(remplir.length ? [{ nom: 'À remplir', compte: remplir.length, icone: 'alerte' as const, urgent: true }] : []),
    ...(renouveler.length ? [{ nom: 'À renouveler', compte: renouveler.length, icone: 'actualise' as const, urgent: true }] : []),
    ...(doubles.length ? [{ nom: 'En double', compte: doubles.length, icone: 'copie' as const }] : []),
    ...(partagees.length || !mots.length ? [{ nom: 'Partagées', compte: partagees.length, icone: 'lien' as const }] : []),
    ...(sites.length || !mots.length ? [{ nom: 'Sites tiers', compte: sites.length, icone: 'external' as const }] : []),
    ...services.map((s) => ({ nom: s.name, compte: s.seules.length })),
  ])
  const aller = (nom: string) => document.getElementById(`vr-${nom}`)?.scrollIntoView({ block: 'start' })

  function ouvrirAjout(bloc: string) { ajout = bloc; siteOuvert = null; etat.ouverte = '' }
  const reunir = (l: Entree[]) => {
    const pris = new Set(toutes.flatMap((e) => [e.nom, ...e.vars.map((v) => v.name)]))
    const groupes = partager(d!.groups, l, pris)
    void etat.grouper(groupes, l).then((ok) => { if (ok) notify.ok(`${groupes.at(-1)!.name} est partagée`) })
  }
  const suivre = () => router.go(hrefs.page('services', 'deploiement'))
  async function envoyer(geste: 'enregistrer' | 'redeployer') {
    const action = geste === 'enregistrer' ? 'Enregistrer quand même' : 'Perdre et redéployer'
    if (perdantes.length && !(await confirmer({ titre: 'Perdre des données ?', message: perdantes.map((e) => `${e.nom} : ${e.perte}`).join('\n\n'), action, annuler: 'Revenir', destructif: true }))) return
    ajout = null
    const relances = await etat.appliquer(geste)
    if (!relances) return
    if (relances.includes('taniere')) suivre()
    else if (relances.length) notify.ok('Enregistré, les services redémarrent', { label: 'Suivre', run: suivre })
    else notify.ok('Enregistré dans Coolify, rien n’a redémarré')
  }
</script>

<svelte:window onbeforeunload={(e) => { if (etat.touches.length) e.preventDefault() }} />

{#snippet tete(titre: string, icone: IconName | '', dit = '', plus?: { label: string; run: () => void })}
  <div class="vr-tete">{#if icone}<Icon name={icone} size={24} />{:else}<LogoService nom={titre} size={24} />{/if}<div><h2 class="ad-h">{titre}</h2>{#if dit}<span class="ad-doux">{dit}</span>{/if}</div>{#if plus}<BoutonIcone icone="plus" label={plus.label} onclick={plus.run} />{/if}</div>
{/snippet}
{#snippet cases(l: Entree[], bloc: string, p = '', avant?: Snippet)}
  <div class="vr-cases">{@render avant?.()}{#each l as e (e.nom)}<Case {e} {bloc} prefixe={p} />{/each}</div>
{/snippet}

<div class="vr" class:ad-page={!seul} class:seul={!!seul}>
  {#if !d}
    {#if etat.nonRegle}<EtatVide icone="cle" titre="Tanière n’a pas encore accès aux variables">{etat.erreur}{#snippet action()}<Bouton variante="contour" onclick={etat.ouvrir}>Réessayer</Bouton>{/snippet}</EtatVide>
    {:else}<Attente titre="Les variables ne sont pas disponibles" texte="Lecture des variables…" erreur={etat.erreur} reessayer={etat.ouvrir} />{/if}
  {:else}
    <div class="vr-barre">
      {#if !seul}<ChampRecherche label="Chercher une variable par nom, service ou rôle" placeholder="Un nom, un service, un rôle" class="vr-cherche" bind:valeur={q} />{/if}
      {#if etat.actualise}<Loader size="sm" label="Mise à jour des valeurs" />{/if}
      {#if etat.touches.length}<Bouton variante="contour" occupe={etat.envoi === 'enregistrer'} disabled={!!etat.envoi} onclick={() => envoyer('enregistrer')}>Enregistrer</Bouton>{/if}
      {#if etat.aRelancer.length}<Bouton icone="envoie" occupe={etat.envoi === 'redeployer'} disabled={!!etat.envoi} onclick={() => envoyer('redeployer')}>Redéployer {etat.aRelancer.length}<span class="vr-mot">{etat.aRelancer.length > 1 ? 'services' : 'service'}</span></Bouton>{/if}
    </div>
    {#if etat.erreur && !etat.actualise}<Alerte ton="attention" titre="Valeurs peut-être dépassées">{etat.erreur}{#snippet action()}<Bouton variante="lien" compact onclick={() => etat.lire(true)}>Réessayer</Bouton>{/snippet}</Alerte>{/if}
    {#if etat.echec}<Alerte ton="danger" titre="L’envoi n’est pas allé au bout">{etat.echec}</Alerte>{/if}
    {#if etat.attendent.length}<Alerte ton="attention" titre="Enregistré, pas encore pris">{liste.format(etat.attendent)} {etat.attendent.length > 1 ? 'gardent leurs anciens' : 'garde ses anciens'} réglages jusqu’au redéploiement.{#snippet action()}<Bouton variante="lien" compact onclick={() => etat.oublierAttente()}>Déjà redéployé</Bouton>{/snippet}</Alerte>{/if}

    <div class="vr-corps">
    {#if !seul}
      <nav class="vr-sommaire" aria-label="Aller à">
        {#each sommaire as x (x.nom)}<button class:urgent={x.urgent} onclick={() => aller(x.nom)}>{#if x.icone}<Icon name={x.icone} size={20} />{:else}<LogoService nom={x.nom} size={20} />{/if}<span>{x.nom}</span><small>{x.compte}</small></button>{/each}
      </nav>
    {/if}
    <div class="vr-blocs">
    {#if !seul}
    {#if remplir.length}<section class="vr-bloc-page" id="vr-À remplir" aria-label="À remplir">{@render tete('À remplir', 'alerte')}{@render cases(remplir, 'remplir')}</section>{/if}
    {#if renouveler.length}<section class="vr-bloc-page" id="vr-À renouveler" aria-label="À renouveler">{@render tete('À renouveler', 'actualise', 'date conseillée passée')}{@render cases(renouveler, 'renouveler')}</section>{/if}
    {#if doubles.length || (refuses.length && !mots.length)}
      <section class="vr-bloc-page" id="vr-En double" aria-label="En double">
        {@render tete('En double', 'copie', doubles.length ? 'même valeur' : '')}
        <div class="vr-doubles">
          {#each doubles as g (g.cle)}
            {@const secret = g.entrees.some((e) => e.secret)}
            {@const bloc = `double:${g.cle}`}
            <div class="vr-double" class:ouvert={g.entrees.some((e) => ouverteDans(bloc, e))}>
              <b class="vr-val">{secret ? 'Même secret' : lisible(g.entrees[0].valeur ?? '')}</b>
              {#each g.entrees as e (e.nom)}<Case {e} {bloc} ligne />{/each}
              <div class="ad-rang"><Bouton variante="contour" onclick={() => reunir(g.entrees)}>Partager</Bouton><Bouton variante="discret" onclick={() => etat.grouper(garderSeparees(d.groups, g.entrees.flatMap((e) => e.vars.map((v) => v.name))), g.entrees)}>Garder séparées</Bouton></div>
            </div>
          {/each}
          {#if refuses.length && !mots.length}<div class="vr-revoir"><Bouton variante="lien" onclick={() => etat.grouper(d.groups.filter((g) => g.shared), [])}>{pluriel(refuses.length, 'groupe gardé séparé, le revoir', 'groupes gardés séparés, les revoir')}</Bouton></div>{/if}
        </div>
      </section>
    {/if}
    {#if partagees.length || !mots.length}
      <section class="vr-bloc-page" id="vr-Partagées" aria-label="Partagées">
        {@render tete('Partagées', 'lien', '', { label: 'Ajouter une variable partagée', run: () => ouvrirAjout('') })}
        {#snippet neuve()}{#if ajout === ''}<Ajout service="" prefixe="" fermer={() => (ajout = null)} />{/if}{/snippet}
        {@render cases(partagees, 'partagees', '', neuve)}
      </section>
    {/if}
    {#if sites.length || !mots.length}
      <section class="vr-bloc-page" id="vr-Sites tiers" aria-label="Sites tiers">
        {@render tete('Sites tiers', 'external', 'pour renouveler les clés', { label: 'Ajouter un site tiers', run: () => { siteOuvert = 'neuf'; ajout = null; etat.ouverte = '' } })}
        <div class="vr-cases">
          {#if siteOuvert === 'neuf'}<SiteTiers site={null} fermer={() => (siteOuvert = null)} />{/if}
          {#each sites as s (s.name)}
            {#if s === siteOuvert}<SiteTiers site={s} fermer={() => (siteOuvert = null)} />
            {:else}<div class="vr-case"><a class="vr-ouvrir" href={s.url} target="_blank" rel="noopener noreferrer"><b class="vr-val">{s.name}</b><span class="vr-nom">{new URL(s.url).hostname.replace(/^www\./, '')}</span><span class="vr-sous">{s.keys.length ? pluriel(s.keys.length, 'clé') : 'aucune clé'}</span></a><BoutonIcone icone="crayon" label="Modifier {s.name}" titre="Modifier" onclick={() => { siteOuvert = s; ajout = null; etat.ouverte = '' }} /></div>{/if}
          {/each}
        </div>
      </section>
    {/if}
    {/if}
    {#each services as s (s.name)}
      <section class="vr-bloc-page" id="vr-{s.name}" aria-label={s.name}>
        {@render tete(s.name, '', !s.deployed ? 'pas dans Coolify' : etat.attendent.includes(s.name) ? 'à redéployer' : '', s.deployed ? { label: `Ajouter une variable à ${s.name}`, run: () => ouvrirAjout(s.name) } : undefined)}
        <div class="vr-colonne">
          {#snippet neuve()}{#if ajout === s.name}<Ajout service={s.name} prefixe={s.prefixe} fermer={() => (ajout = null)} />{/if}{/snippet}
          {@render cases(s.seules, s.name, s.prefixe, neuve)}
          {#if s.communes.length}<div class="vr-communes"><p class="ad-doux">{pluriel(s.communes.length, 'partagée avec d’autres', 'partagées avec d’autres')}</p>{@render cases(s.communes, s.name, s.prefixe)}</div>{/if}
        </div>
      </section>
    {/each}
    {#if rien}<EtatVide icone="cherche">Rien ne correspond.</EtatVide>{/if}
    {#if seul && !services.length}<EtatVide icone="cle">Aucune variable connue pour ce service.</EtatVide>{/if}
    </div></div>
  {/if}
</div>
