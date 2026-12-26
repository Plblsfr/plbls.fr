<script lang="ts">
  import { Icon, Segments, Bouton } from '@plbls/ui-svelte'
  import { jourLong, jourMoyen, majuscule, nomMois, valeur } from './formats'
  import { sablierApi, type Profil, type ValeurPublique } from './sablier'
  import SablierMedaille from './SablierMedaille.svelte'
  import { NOM_DOMAINE } from './stats'
  import FilmBadgeLigne from '../entracte/FilmBadgeLigne.svelte'

  let { id, mien = false, onregler, version = 0, onlu }: { id: string; mien?: boolean; onregler?: () => void; version?: number; onlu?: (p: Profil | null) => void } = $props()
  let profil = $state.raw<Profil | null>(null)
  let choix = $state<'mois' | 'total'>('mois')

  let lu = ''
  $effect(() => {
    const cible = id
    void version
    if (cible !== lu) profil = null
    lu = cible
    let actif = true
    sablierApi.profil(cible).then((p) => { if (actif) { profil = p; onlu?.(p) } }, () => { if (actif) onlu?.(null) })
    return () => { actif = false }
  })

  const aujourdhui = new Date()
  const moisCourant = majuscule(nomMois(`${aujourdhui.getFullYear()}-${String(aujourdhui.getMonth() + 1).padStart(2, '0')}-01`))
  const stats = $derived(!!profil && (profil.month.length > 0 || profil.total.length > 0 || !!profil.first_day))
  const badges = $derived(profil?.badges ?? [])
  const visible = $derived(!!profil && (stats || profil.trophies.length > 0 || badges.length > 0))
  const onglet = $derived<'mois' | 'total'>(profil && !profil.month.length ? 'total' : profil && !profil.total.length && !profil.first_day ? 'mois' : choix)
  const liste = $derived<ValeurPublique[]>(profil ? (onglet === 'mois' ? profil.month : profil.total) : [])
  const libelle = (v: ValeurPublique) => (v.domain === 'entracte' || v.domain === 'virage' ? `${v.label} · ${NOM_DOMAINE[v.domain]}` : v.label)
</script>

{#if profil && visible}
  <div class="sab-profil" data-bloc="stats-profil">
    {#if stats}
      <section class="sab-sec" aria-label="Stats publiques">
        <div class="sab-tete" style:align-items="center">
          <h3 class="sab-h3" style:display="flex" style:align-items="center" style:gap="8px"><Icon name="sablier" size={18} />Stats</h3>
          {#if profil.month.length && (profil.total.length || profil.first_day)}
            <Segments label="Période des stats" valeur={onglet} onchange={(v) => (choix = v)} options={[{ valeur: 'mois', label: moisCourant }, { valeur: 'total', label: 'Total' }]} />
          {:else}
            <span class="sab-note">{onglet === 'mois' ? moisCourant : 'Total'}</span>
          {/if}
        </div>
        {#if liste.length}
          <div class="sab-g sab-g2">
            {#each liste as v (v.key)}<div class="sab-card sab-card--creux"><div class="sab-tile"><span>{libelle(v)}</span><b>{valeur(v.value, v.unit)}</b></div></div>{/each}
          </div>
        {/if}
        {#if onglet === 'total' && profil.first_day}<p class="sab-note">Depuis le {jourLong(profil.first_day)}.</p>{/if}
      </section>
    {/if}
    {#if profil.trophies.length}
      <section class="sab-sec" aria-label="Trophées publics">
        <h3 class="sab-h3">Trophées</h3>
        <ul>
          {#each profil.trophies as t, n (n)}
            <li><SablierMedaille icone={t.icon} taille="m" /><div class="sab-col sab-grow" style:gap="2px"><p class="sab-h3">{t.name}</p><p class="sab-note">{t.tier >= 2 ? `Palier ${t.tier} · ` : ''}{jourMoyen(t.unlocked_at)}</p></div></li>
          {/each}
        </ul>
      </section>
    {/if}
    {#if badges.length}
      <section class="sab-sec" aria-label="Badges d’Entracte">
        <h3 class="sab-h3">Badges d’Entracte</h3>
        <ul>
          {#each badges as b (b.key)}<li><FilmBadgeLigne badge={b} /></li>{/each}
        </ul>
      </section>
    {/if}
    {#if mien && onregler}
      <div class="sab-ligne"><Bouton variante="contour" compact onclick={onregler}>Régler ce que j’affiche</Bouton></div>
    {/if}
  </div>
{/if}
