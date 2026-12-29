<script lang="ts">
  import { Bouton } from '@plbls/ui-svelte'
  import { tick } from 'svelte'
  import Champ from './Champ.svelte'
  import { etat } from './etat.svelte'
  import Services from './Services.svelte'
  import { type Entree, NOM, nomPropre, semblerSecret } from './variables'

  let { service, prefixe, fermer }: { service: string; prefixe: string; fermer: () => void } = $props()

  let nom = $state('')
  let valeur = $state('')
  // svelte-ignore state_referenced_locally
  let partage = $state(!service)
  // svelte-ignore state_referenced_locally
  let pour = $state<string[]>(service ? [service] : [])
  let boite: HTMLElement
  const propre = $derived(nomPropre(nom))
  const trouvee = $derived(propre ? etat.entrees.find((e) => [propre, prefixe + propre].some((n) => e.nom === n || e.vars.some((v) => v.name === n))) : undefined)
  const final = $derived(trouvee?.nom ?? (propre && !partage && !propre.startsWith(prefixe) ? prefixe + propre : propre))
  const refus = $derived(!final ? '' : /^(COOLIFY|SERVICE)_/.test(final) ? 'Ce début de nom est réservé à Coolify.' : NOM.test(final) ? '' : 'Un nom commence par une lettre et ne contient que des lettres, des chiffres et des _.')
  const deja = $derived(!!trouvee && pour.every((s) => trouvee.services.includes(s)))
  const pret = $derived(!!final && !refus && pour.length > 0 && (trouvee ? !!valeur || (!deja && trouvee.remplie && !trouvee.differe) : !!valeur))
  const dit = $derived(refus || (trouvee
    ? valeur ? `${final} existe : sa valeur changera dans tous ses services` : deja ? `${final} est déjà là` : trouvee.remplie && !trouvee.differe ? `${final} existe : même valeur, rien à recopier` : `${final} existe sans valeur unique : écris-la`
    : final && final !== nom.trim().toUpperCase() ? `Sera enregistrée sous ${final}` : ''))
  const partagees = $derived(service && !trouvee ? etat.entrees.filter((e) => e.services.length > 1 && !e.services.includes(service) && e.remplie && !e.differe && e.nom.includes(propre)).sort((a, b) => b.services.length - a.services.length).slice(0, 4) : [])
  const choix = $derived(etat.donnees!.services.filter((s) => s.deployed).map((s) => ({ nom: s.name, coche: pour.includes(s.name) })))

  const viser = (c: string) => boite.querySelector<HTMLInputElement>(c)?.focus({ preventScroll: true })
  async function saisir(t: string) {
    const m = t.match(/^\s*([\w-]+)\s*=\s*([\s\S]*)$/)
    nom = m ? m[1] : t
    if (!m) return
    valeur = m[2].trim().replace(/^(["'])([\s\S]*)\1$/, '$2')
    await tick()
    viser('.vr-valeur')
  }
  function donner(e: Entree, services: string[]) {
    for (const s of services) {
      const a = etat.entrees.find((x) => x.nom === e.nom)!
      if (!a.services.includes(s)) etat.donner(a, s, true)
    }
  }
  function ajouter() {
    if (!pret) return
    if (trouvee) {
      if (valeur) etat.ecrire(trouvee, valeur)
      donner(trouvee, pour)
    } else etat.modifier(final, { valeur, services: [...pour] })
    nom = ''
    valeur = ''
    viser('.vr-ajout-nom')
  }
  function touche(e: KeyboardEvent) {
    if (e.key === 'Enter') { e.preventDefault(); if (final) viser('.vr-valeur') }
    else if (e.key === 'Escape') fermer()
  }
  function apparaitre(el: HTMLElement) {
    boite = el
    el.scrollIntoView({ block: 'nearest' })
    viser('.vr-ajout-nom')
  }
</script>

<div class="vr-panneau vr-ajout" role="group" aria-label="Ajouter une variable" use:apparaitre>
  <div class="vr-deux">
    <label class="ad-champ">Nom<input class="plbls-input vr-ajout-nom" autocomplete="off" autocapitalize="characters" spellcheck="false" placeholder={prefixe ? `${prefixe}…` : 'NOM'} value={nom} oninput={(e) => saisir(e.currentTarget.value)} onkeydown={touche} /></label>
    <div class="ad-champ"><span aria-hidden="true">Valeur</span><Champ nom={final} {valeur} secret={trouvee ? trouvee.secret : semblerSecret(final)} classe="vr-valeur" generable={!trouvee && !!final} ecrire={(v) => (valeur = v)} onentree={ajouter} onechap={fermer} /></div>
  </div>
  <p class="vr-dit" role="status">{dit}</p>
  {#if partage}<div class="vr-bloc"><p>Services qui la reçoivent</p><Services {choix} basculer={(s, oui) => (pour = oui ? [...pour, s] : pour.filter((x) => x !== s))} /></div>{/if}
  {#if partagees.length}
    <div class="vr-bloc"><p>Ou prendre une variable déjà partagée</p>
      <div class="ad-rang">{#each partagees as e (e.nom)}<Bouton variante="contour" compact icone="plus" class="vr-prendre" onclick={() => { donner(e, [service]); nom = '' }}>{e.nom}</Bouton>{/each}</div>
    </div>
  {/if}
  <div class="ad-rang vr-fin">
    {#if !partage && !trouvee}<Bouton variante="discret" onclick={() => (partage = true)}>Partager</Bouton>{/if}
    <Bouton variante="contour" onclick={fermer}>Fermer</Bouton>
    <Bouton disabled={!pret} onclick={ajouter}>Ajouter</Bouton>
  </div>
</div>
