<script lang="ts">
  import { Alerte, Bouton, pluriel, Segments } from '@plbls/ui-svelte'
  import { tick } from 'svelte'
  import Champ from './Champ.svelte'
  import { etat } from './etat.svelte'
  import Services from './Services.svelte'
  import { age, duree, duCoffre, DUREES, enRetard, type Entree, faitPerdre, garderSeparees, lisible, siteDe } from './variables'

  let { e }: { e: Entree } = $props()

  const d = $derived(etat.donnees!)
  const nom = $derived(e.nom)
  const site = $derived(siteDe(e, d.sites))
  const verrou = $derived(e.vars.some((v) => v.locked))
  const inconnue = $derived(e.vars.some((v) => !v.known) && e.places.length > 0)
  const dansFichier = $derived(e.places.some((p) => p.filled && !p.in_coolify) && e.modif.valeur === undefined)
  const absents = $derived(e.places.filter((p) => !p.deployed).map((p) => p.service))
  const texte = $derived(e.modif.valeur ?? (e.differe ? '' : (e.vars[0].value ?? etat.revelees[nom] ?? '')))
  const indice = $derived(e.differe ? 'plusieurs valeurs' : verrou ? 'verrouillée, tu peux la remplacer' : e.secret && e.remplie ? '••••••••' : 'valeur')
  const jours = $derived(duree(e, d.rotations))
  const depuis = $derived(age(e, Date.now()))
  const durees = $derived([...DUREES, ...(DUREES.some(([n]) => n === jours) ? [] : [[jours, `${jours} jours`] as [number, string]])].map(([n, t]) => ({ valeur: String(n), label: n && n === e.vars[0].advised_days ? `${t} (conseillé)` : t })))
  const choix = $derived(d.services.filter((s) => s.deployed).map(({ name }) => {
    const p = e.places.find((x) => x.service === name)
    return { nom: name, coche: e.services.includes(name), fige: p && !p.in_coolify ? 'Le code de ce service la demande' : undefined }
  }))
  const noms = $derived(e.vars.length > 1 ? e.vars.map((v) => `${v.name} pour ${v.places.length > 2 ? pluriel(v.places.length, 'service') : v.places.map((p) => p.service).join(' et ')}`).join(', ') : '')
  const cote = (s: string) => e.vars.find((v) => v.places.some((p) => p.service === s))!

  async function fermer() {
    const ouverte = etat.ouverte
    etat.ouverte = ''
    await tick()
    document.querySelector<HTMLElement>(`[data-case="${ouverte}"]`)?.focus({ preventScroll: true })
  }
  async function prendre(service: string, valeur: string | null) {
    const v = valeur ?? (await etat.reveler(e, service))
    if (v !== null) etat.modifier(nom, { valeur: v })
  }
  const remettre = () => etat.oublier([nom])
  const renvoyer = (cible: string, oui: boolean) => etat.sites(d.sites.map((s) => ({ ...s, keys: s.name === cible && oui ? [...s.keys, ...e.vars.map((v) => v.name)] : s.keys.filter((k) => !e.vars.some((v) => v.name === k)) })))
  function apparaitre(el: HTMLElement) {
    el.scrollIntoView({ block: 'nearest' })
    const champ = el.querySelector<HTMLInputElement>('.vr-valeur')
    if (matchMedia('(pointer:coarse)').matches) el.focus({ preventScroll: true })
    else champ?.focus({ preventScroll: true })
  }
</script>

<div class="vr-panneau" role="group" aria-label={nom} tabindex="-1" use:apparaitre>
  <div class="vr-haut">
    <div class="vr-titre"><code>{nom}</code><p>{e.vars[0].role ?? (e.places.length ? 'Absente de variables.toml, le fichier du dépôt qui décrit les variables.' : 'Nouvelle variable.')}</p></div>
    <div class="ad-rang">
    {#if e.groupe}<Bouton variante="contour" onclick={() => etat.grouper(garderSeparees(d.groups, e.vars.map((v) => v.name)), [e])}>Séparer</Bouton>{/if}
    {#if Object.keys(e.modif).length}<Bouton variante="contour" onclick={remettre}>{e.places.length ? 'Remettre' : 'Retirer'}</Bouton>{/if}
    <Bouton onclick={fermer}>OK</Bouton>
    </div>
  </div>
  {#if e.perte}<Alerte ton={faitPerdre(e) ? 'danger' : 'attention'} titre="Perte de données si on la change">{e.perte}</Alerte>{/if}
  {#if e.note}<p>{e.note}</p>{/if}
  {#if duCoffre(e)}<p>Sa valeur vient d’un coffre. La remplacer ici coupe ce lien.</p>{/if}
  {#if inconnue}<p>Tanière la traite comme un secret tant que le fichier ne la décrit pas.</p>{/if}
  {#if e.differe}
    <div class="vr-valeurs">
      <p>{verrou && e.vars.length === 1 ? 'Coolify ne rend pas toutes ses valeurs, elles peuvent être différentes.' : 'Les services n’ont pas la même valeur. Choisis celle à mettre partout.'}</p>
      {#each e.places.filter((p) => p.filled) as p (`${cote(p.service).name} ${p.service}`)}
        <div class="ad-rang"><span class="ad-grow"><b>{p.service}</b> <span class="vr-val">{p.locked ? 'verrouillée' : p.value === null ? '••••••' : lisible(p.value)}</span></span>{#if !p.locked}<Bouton variante="contour" compact onclick={() => prendre(p.service, p.value)}>Prendre celle-ci</Bouton>{/if}</div>
      {/each}
    </div>
  {/if}
  <Champ {nom} valeur={texte} secret={e.secret} {indice} classe="vr-valeur" generable={e.secret && !e.externe && !site} voir={e.remplie && !e.differe && !verrou && e.places.length ? () => etat.reveler(e) : undefined} ecrire={(v) => etat.ecrire(e, v)} onentree={fermer} onechap={fermer}>
    {#if site}<a class="plbls-button plbls-button--outline" href={site.url} target="_blank" rel="noopener noreferrer">Ouvrir {site.name}</a>{/if}
  </Champ>
  {#if dansFichier}<p class="ad-doux">{e.places.some((p) => p.in_coolify) ? 'Une partie des services la lit' : 'Valeur lue'} dans plbls.env. L’enregistrer ici la met dans Coolify, qui l’emporte.</p>{/if}
  {#if e.secret && !e.perte}
    <div class="vr-bloc">
      <p>Rotation{#if depuis !== null}<span class="ad-doux vr-suite">{depuis ? `changé il y a ${pluriel(depuis, 'jour')}` : 'changé aujourd’hui'}{enRetard(e, d.rotations, Date.now()) ? ', à renouveler' : ''}</span>{/if}</p>
      <Segments label="Rotation conseillée" apparence="puces" valeur={String(jours)} options={durees} onchange={(j) => etat.tourner(e, Number(j))} />
    </div>
  {/if}
  <div class="vr-bloc">
    <p>{e.services.length ? pluriel(e.services.length, 'service la reçoit', 'services la reçoivent') : 'Plus aucun service ne la reçoit'}</p>
    {#if noms}<p class="ad-doux">Chaque service garde son nom : {noms}.</p>{/if}
    <Services {choix} basculer={(s, oui) => etat.donner(e, s, oui)} />
    {#if absents.length}<p class="ad-doux">Pas dans Coolify : {absents.join(', ')}.</p>{/if}
  </div>
  {#if d.sites.length && (e.externe || site)}
    <div class="vr-bloc"><p>Se renouvelle sur le site de</p><Services choix={d.sites.map((s) => ({ nom: s.name, coche: s === site }))} basculer={renvoyer} /></div>
  {/if}
</div>
