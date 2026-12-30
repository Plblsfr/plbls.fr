<script lang="ts">
  import { Bouton, BoutonIcone, Icon, Segments, saisir, type IconName } from '@plbls/ui-svelte'
  import { notify } from '../../../socle/lib/ui'
  import { pellicule } from '../pellicule.svelte'
  import Courbes from './Courbes.svelte'
  import Curseur from './Curseur.svelte'
  import { SUGGESTIONS, contient, type Editeur } from './etat.svelte'
  import { CADRE_PLEIN, FILTRES, GROUPES, REGLAGES, REGLAGES_ZONE, ZONES, ajusterFormat, copiable, cssFiltre, pivoter, retourner, tailleTournee, type OutilNote, type Reglage, type Trait, type Zone } from './modele'
  import Historique from './Historique.svelte'
  import Regle from './Regle.svelte'

  let { ed, large, oncopier, onretablir }: { ed: Editeur; large: boolean; oncopier: () => void; onretablir: () => void } = $props()

  let choisi = $state<Reglage>('exposure')
  let axe = $state<'straighten' | 'tiltX' | 'tiltY'>('straighten')
  let zone = $state<Zone | null>(null)

  const signe = (v: number) => `${v > 0 ? '+' : v < 0 ? '−' : ''}${String(Math.abs(v)).replace('.', ',')}`
  const reglage = $derived(REGLAGES.find((d) => d.cle === choisi)!)
  const [W, H] = $derived(tailleTournee(ed.r, ed.largeur, ed.hauteur))
  const formats = $derived([{ label: 'Libre', f: null }, { label: 'Original', f: W / H }, { label: 'Carré', f: 1 }, { label: '4:3', f: W < H ? 3 / 4 : 4 / 3 }, { label: '16:9', f: W < H ? 9 / 16 : 16 / 9 }])
  const AXES = { straighten: { label: 'Redresser', max: 45, pas: 0.5, unite: '°' }, tiltX: { label: 'Perspective horizontale', max: 100, pas: 1, unite: '' }, tiltY: { label: 'Perspective verticale', max: 100, pas: 1, unite: '' } }
  const OUTILS: { cle: Trait['tool']; label: string; icone: IconName }[] = [{ cle: 'erase', label: 'Effacer un détail', icone: 'gomme' }, { cle: 'light', label: 'Lumière', icone: 'soleil' }, { cle: 'color', label: 'Couleur', icone: 'goutte' }, { cle: 'blur', label: 'Flou', icone: 'contraste' }, { cle: 'sharp', label: 'Netteté', icone: 'etincelle' }]
  const NOTES: { cle: OutilNote | 'erase'; label: string; icone: IconName }[] = [{ cle: 'pen', label: 'Stylo', icone: 'crayon' }, { cle: 'highlight', label: 'Surligneur', icone: 'surligne' }, { cle: 'arrow', label: 'Flèche', icone: 'fleche' }, { cle: 'text', label: 'Texte', icone: 'texte' }, { cle: 'erase', label: 'Gomme', icone: 'gomme' }]
  const COULEURS = [['#f7f3ee', 'Blanc'], ['#0e0d0c', 'Noir'], ['#f6c6d6', 'Rose'], ['#e8634a', 'Rouge'], ['#f2c14e', 'Jaune'], ['#5fb37a', 'Vert'], ['#5a8fd8', 'Bleu']]

  const regler = (c: Reglage, v: number) => ed.regler({ [c]: v })
  async function valider(c: Reglage) {
    const v = ed.r[c] ?? 0
    if (c === 'blur' && v && !(await ed.zone('sujet'))) { ed.regler({ blur: ed.passes[ed.position].r.blur }); return }
    ed.valider(`${REGLAGES.find((d) => d.cle === c)!.label} ${signe(v)}`)
  }

  function formater(f: number | null) {
    ed.format = f
    ed.faire(f ? 'Format' : 'Cadre libre', { crop: f ? ajusterFormat(ed.r.crop ?? CADRE_PLEIN, f, W, H) : ed.r.crop })
  }
  function tourner() {
    ed.r = pivoter(ed.r)
    if (ed.format) ed.format = 1 / ed.format
    ed.valider('Pivoter')
  }

  async function choisirZone(z: Zone) {
    if (zone === z) { zone = null; return }
    if (await ed.zone(z === 'sky' ? 'ciel' : 'sujet')) zone = z
  }

  async function memoriser() {
    const nom = (await saisir({ titre: 'Nouveau préréglage', action: 'Enregistrer', saisie: { label: 'Nom du préréglage' } }))?.trim()
    if (nom) { ed.memoriser(nom); notify.ok(`Préréglage « ${nom} » enregistré sur cet appareil.`) }
  }
</script>

{#snippet pastille(icone: IconName, label: string, actif: boolean, onclick: () => void, valeur?: string)}
  <button type="button" class="pel-ed-pastille" aria-pressed={actif} {onclick}><span>{#if valeur}{valeur}{:else}<Icon name={icone} size={20} />{/if}</span>{label}</button>
{/snippet}

<div class="pel-ed-panneau" data-onglet={ed.onglet}>
  {#if ed.onglet === 'suggestions'}
    <div class="pel-ed-titre"><h2>Suggestions</h2><small>Calculées sur ton appareil</small></div>
    <div class="pel-ed-cartes">
      {#each SUGGESTIONS as s (s.cle)}
        {@const cle = s.cle}
        <button type="button" class="pel-ed-carte" aria-pressed={cle === 'gomme' ? undefined : contient(ed.r, ed.suggestion(cle))} disabled={ed.calcul} onclick={() => { if (cle === 'gomme') { ed.outil = 'erase'; ed.onglet = 'retouche' } else void ed.suggerer(cle, s.titre) }}>
          <span class="pel-ed-rond"><Icon name={s.icone} size={18} /></span><span><strong>{s.titre}</strong><small>{s.texte}</small></span>
        </button>
      {/each}
    </div>
  {:else if ed.onglet === 'recadrer'}
    <Segments label="Axe" apparence="puces" bind:valeur={axe} options={[{ valeur: 'straighten', label: 'Redresser' }, { valeur: 'tiltX', label: 'Horizontale' }, { valeur: 'tiltY', label: 'Verticale' }]} />
    {@const a = AXES[axe]}
    <Regle nomme label={a.label} valeur={ed.r[axe] ?? 0} min={-a.max} max={a.max} pas={a.pas} unite={a.unite} onregler={(v) => ed.regler({ [axe]: v })} onvalider={() => ed.valider(`${a.label} ${signe(ed.r[axe] ?? 0)}${a.unite}`)} />
    <div class="pel-ed-defile" role="group" aria-label="Format">
      {#each formats as f (f.label)}<button type="button" class="v-chip" aria-pressed={f.f === null ? ed.format === null : ed.format !== null && Math.abs(ed.format - f.f) < 1e-6 && formats.find((x) => x.f !== null && Math.abs(x.f - f.f!) < 1e-6) === f} onclick={() => formater(f.f)}>{f.label}</button>{/each}
    </div>
    <div class="pel-ed-rangee">
      <Bouton variante="contour" icone="actualise" onclick={tourner}>Pivoter</Bouton>
      <Bouton variante="contour" icone="miroir" onclick={() => { ed.r = retourner(ed.r); ed.valider('Miroir') }}>Miroir</Bouton>
    </div>
  {:else if ed.onglet === 'reglages'}
    {#if large}
      <Bouton variante="contour" bloc icone="baguette" onclick={() => ed.suggerer('ameliorer', 'Améliorer')}>Améliorer automatiquement</Bouton>
      {#each GROUPES as g, i (g.titre)}
        <details class="pel-ed-groupe" open={i < 2}>
          <summary>{g.titre}<small>{g.reglages.length} réglages</small></summary>
          {#each g.reglages as d (d.cle)}<Curseur label={d.label} min={d.min} valeur={ed.r[d.cle] ?? 0} onregler={(v) => regler(d.cle, v)} onvalider={() => valider(d.cle)} />{/each}
        </details>
      {/each}
      <details class="pel-ed-groupe"><summary>Courbes et niveaux</summary><Courbes {ed} /></details>
    {:else}
      <Regle label={reglage.label} valeur={ed.r[choisi] ?? 0} min={reglage.min} onregler={(v) => regler(choisi, v)} onvalider={() => valider(choisi)} />
      <div class="pel-ed-defile" role="group" aria-label="Réglage">
        {@render pastille('baguette', 'Auto', contient(ed.r, ed.auto), () => ed.suggerer('ameliorer', 'Améliorer'))}
        {#each REGLAGES as d (d.cle)}{@render pastille(d.icone, d.label, choisi === d.cle, () => (choisi = d.cle), ed.r[d.cle] ? signe(ed.r[d.cle]!) : undefined)}{/each}
      </div>
    {/if}
  {:else if ed.onglet === 'courbes'}
    <Courbes {ed} />
  {:else if ed.onglet === 'filtres'}
    {#if ed.r.filter}<Curseur label="Intensité" min={0} valeur={ed.r.strength ?? 100} defaut={100} unite=" %" onregler={(v) => ed.regler({ strength: v })} onvalider={() => ed.valider(`Intensité ${ed.r.strength ?? 100}`)} />{/if}
    <div class="pel-ed-filtres" role="group" aria-label="Filtre">
      {#each FILTRES as f (f.cle)}
        <button type="button" class="pel-ed-filtre" aria-pressed={(ed.r.filter ?? '') === f.cle} onclick={() => ed.faire(f.cle ? `Filtre ${f.label}` : 'Sans filtre', { filter: f.cle || undefined, strength: f.cle ? 100 : undefined })}><img src={ed.vignette} alt="" style:filter={cssFiltre(f) || undefined} />{f.label}</button>
      {/each}
    </div>
    <div class="pel-ed-titre"><h2>Mes préréglages</h2><Bouton variante="lien" compact disabled={!Object.keys(copiable(ed.r)).length} onclick={memoriser}>Enregistrer celui-ci</Bouton></div>
    {#if ed.prereglages.length}
      <ul class="pel-ed-prereglages">
        {#each ed.prereglages as p (p.nom)}<li><button type="button" class="v-chip" aria-pressed={JSON.stringify(copiable(ed.r)) === JSON.stringify(p.reglages)} onclick={() => ed.appliquer(p.reglages, `Préréglage ${p.nom}`)}>{p.nom}</button><BoutonIcone icone="x" taille="sm" label="Oublier le préréglage {p.nom}" titre="Oublier" onclick={() => ed.oublier(p.nom)} /></li>{/each}
      </ul>
    {:else}<p class="pel-regle-aide">Enregistre tes réglages pour les réutiliser sur d’autres photos.</p>{/if}
  {:else if ed.onglet === 'retouche'}
    <div class="pel-ed-curseurs">
      <Curseur label="Taille" min={1} valeur={ed.taille} defaut={30} onregler={(v) => (ed.taille = v)} />
      {#if ed.outil !== 'erase'}
        {@const outil = ed.outil}
        <Curseur label="Douceur" min={0} valeur={ed.douceur} defaut={50} onregler={(v) => (ed.douceur = v)} />
        {#if ed.r.strokes?.some((t) => t.tool === outil)}<Curseur label="Force" min={outil === 'blur' || outil === 'sharp' ? 0 : -100} valeur={ed.r.local?.[outil] ?? 0} onregler={(v) => ed.regler({ local: { ...ed.r.local, [outil]: v } })} onvalider={() => ed.valider(`Force ${signe(ed.r.local?.[outil] ?? 0)}`)} />{/if}
      {/if}
    </div>
    <div class="pel-ed-defile" role="group" aria-label="Outil de retouche">
      {#each OUTILS as o (o.cle)}{@render pastille(o.icone, o.label, ed.outil === o.cle, () => (ed.outil = o.cle))}{/each}
    </div>
    <div class="pel-ed-masques" role="group" aria-label="Masque automatique">
      <span>Masque auto</span>
      {#each ZONES as z (z.cle)}<button type="button" class="v-chip" aria-pressed={zone === z.cle} disabled={ed.calcul} onclick={() => choisirZone(z.cle)}>{z.label}</button>{/each}
    </div>
    {#if zone}
      {@const z = zone}
      <div class="pel-ed-curseurs">
        {#each REGLAGES_ZONE as d (d.cle)}<Curseur label={d.label} valeur={ed.r.zones?.[z]?.[d.cle] ?? 0} onregler={(v) => ed.regler({ zones: { ...ed.r.zones, [z]: { ...ed.r.zones?.[z], [d.cle]: v } } })} onvalider={() => ed.valider(`${ZONES.find((x) => x.cle === z)!.label}, ${d.label.toLowerCase()} ${signe(ed.r.zones?.[z]?.[d.cle] ?? 0)}`)} />{/each}
      </div>
    {/if}
  {:else if ed.onglet === 'annoter'}
    <div class="pel-ed-couleurs" role="group" aria-label="Couleur">
      {#each COULEURS as [c, nom] (c)}<button type="button" aria-label={nom} title={nom} aria-pressed={ed.couleur === c} style:--teinte={c} onclick={() => (ed.couleur = c)}></button>{/each}
    </div>
    <Curseur label="Épaisseur" min={1} valeur={ed.epaisseur} defaut={30} onregler={(v) => (ed.epaisseur = v)} />
    <div class="pel-ed-defile" role="group" aria-label="Outil d’annotation">
      {#each NOTES as o (o.cle)}{@render pastille(o.icone, o.label, ed.outilNote === o.cle, () => (ed.outilNote = o.cle))}{/each}
    </div>
    <p class="pel-regle-aide">Les annotations restent un calque : l’original n’est pas touché</p>
  {:else}
    <div class="pel-ed-liste">
      <p class="pel-regle-aide">Garde le doigt sur la photo pour revoir l’avant</p>
      <Bouton variante="contour" bloc icone="courbe" onclick={() => (ed.onglet = 'courbes')}>Courbes et niveaux</Bouton>
      <Bouton variante="contour" bloc icone="copie" disabled={!Object.keys(copiable(ed.r)).length} onclick={oncopier}>Copier la retouche</Bouton>
      {#if pellicule.retoucheCopiee}<Bouton variante="contour" bloc icone="pinceau" onclick={() => ed.appliquer(pellicule.retoucheCopiee!, 'Retouche collée')}>Coller la retouche</Bouton>{/if}
      <Bouton variante="contour" bloc icone="telecharge" occupe={ed.occupe === 'exporter'} onclick={() => ed.exporter()}>Exporter une copie</Bouton>
      <Bouton variante="contour" bloc icone="retablis" disabled={ed.vierge} onclick={onretablir}>Revenir à l’original</Bouton>
    </div>
    <Historique {ed} />
  {/if}
</div>
