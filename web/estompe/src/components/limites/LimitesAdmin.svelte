<script lang="ts">
  import { Attente, BarreActions, confirmer, Alerte, Progression, Etiquette, Bouton, pluriel } from '@plbls/ui-svelte'
  import { api } from '../../lib/api'
  import { sizeLabel } from '../../lib/files'
  import { UNITES, decomposer, enOctets, type Unite } from '../../lib/limites'
  import { messageOf } from '../../lib/ui'
  import type { AdminLimit } from '../../lib/types'

  let limites = $state<AdminLimit[]>([])
  let occupe = $state<number | null>(null)
  let saisies = $state<Record<string, { valeur: string; unite: Unite }>>({})
  let busy = $state('')
  let info = $state('')
  let erreurLecture = $state('')
  let echecs = $state<Record<string, string>>({})

  const remplir = (l: AdminLimit) => (saisies[l.key] = decomposer(l.bytes))
  const charger = () =>
    api.adminLimits().then((r) => { limites = r.limits; occupe = r.storage_bytes; r.limits.forEach(remplir); erreurLecture = '' }).catch((e) => { erreurLecture = messageOf(e, 'Impossible de lire les limites pour le moment.') })
  void charger()

  const octets = (l: AdminLimit) => (saisies[l.key] ? enOctets(saisies[l.key].valeur, saisies[l.key].unite) : null)
  const erreur = (l: AdminLimit) => {
    const n = octets(l)
    if (n === null) return 'Nombre positif attendu'
    return n < l.min || n > l.max ? `Entre ${sizeLabel(l.min)} et ${sizeLabel(l.max)}` : ''
  }
  const modifiee = (l: AdminLimit) => !!saisies[l.key] && octets(l) !== l.bytes
  const modifiees = $derived(limites.filter(modifiee))
  const fautive = $derived(modifiees.some((l) => erreur(l)))
  const annuler = () => { limites.forEach(remplir); echecs = {} }
  const stockage = $derived(limites.find((l) => l.key === 'storage'))
  const usage = $derived(stockage && occupe !== null ? Math.min(100, (occupe / stockage.bytes) * 100) : null)

  const remplacer = (l: AdminLimit) => { limites = limites.map((x) => (x.key === l.key ? l : x)); remplir(l) }

  async function enregistrer(e: SubmitEvent) {
    e.preventDefault()
    if (busy || fautive || !modifiees.length) return
    const aEcrire = modifiees
    const reduit = aEcrire.find((l) => l.key === 'storage' && occupe !== null && octets(l)! < occupe)
    if (reduit && !(await confirmer({ titre: 'Réduire le stockage', message: `Les fichiers occupent déjà ${sizeLabel(occupe!)} : plus aucun envoi ne sera accepté tant que de la place n'aura pas été libérée. Continuer ?`, action: 'Réduire', destructif: true }))) return
    busy = 'tout'
    info = ''
    echecs = {}
    const faites: string[] = []
    for (const l of aEcrire) {
      const n = octets(l)!
      try {
        remplacer(await api.setAdminLimit(l.key, n))
        faites.push(`${l.label} : ${sizeLabel(n)}`)
      } catch (err) { echecs[l.key] = messageOf(err, 'La limite n’a pas été enregistrée. Ta valeur est gardée, réessaie.') }
    }
    info = faites.join(' · ')
    busy = ''
  }

  async function reinitialiser(l: AdminLimit) {
    if (busy) return
    busy = l.key
    info = ''
    delete echecs[l.key]
    try {
      const r = await api.resetAdminLimit(l.key)
      remplacer(r)
      info = `${l.label} : valeur par défaut (${sizeLabel(r.bytes)})`
    } catch (e) { echecs[l.key] = messageOf(e, 'La valeur par défaut n’a pas été remise. Réessaie.') } finally { busy = '' }
  }
</script>

<section class="v-card adm-card">
  <p class="v-note">Appliquées dès l'envoi suivant, sans redémarrage. Les tailles de fichier, de vidéo, de vocal, d'image et d'emoji sont aussi transmises aux applications ouvertes.</p>
  {#if stockage && occupe !== null}
    <div class="lim-usage">
      <span class="v-eyebrow">Stockage utilisé</span>
      <b>{sizeLabel(occupe)} <span class="v-mute">sur {sizeLabel(stockage.bytes)}</span></b>
      {#if usage !== null}<Progression valeur={usage} label="Stockage utilisé" seuilDanger={0.9} />{/if}
    </div>
  {/if}
  {#if info}<Alerte ton="ok">{info}</Alerte>{/if}
  <form class="lim-form" onsubmit={enregistrer}>
  <ul class="lim-liste">
    {#each limites as l (l.key)}
      {@const err = erreur(l)}
      <li>
        <div class="lim-ligne">
          <div class="lim-t">
            <label for="lim-{l.key}"><b>{l.label}</b></label>
            {#if l.custom}<Etiquette ton="ok">modifiée</Etiquette>{/if}
            <span class="v-note">{l.description}</span>
            <span class="v-note">par défaut {sizeLabel(l.default)}{l.updated_at ? ` · modifiée le ${new Date(l.updated_at).toLocaleDateString('fr-FR')}` : ''}</span>
          </div>
          {#if echecs[l.key]}<div class="lim-echec"><Alerte ton="danger">{echecs[l.key]}</Alerte></div>{/if}
          {#if saisies[l.key]}
            <div class="lim-champ">
              <input id="lim-{l.key}" class="plbls-input v-mono" inputmode="decimal" aria-invalid={!!err} aria-describedby={err ? `lim-err-${l.key}` : undefined} bind:value={saisies[l.key].valeur} />
              <select class="plbls-input" aria-label="Unité ({l.label})" bind:value={saisies[l.key].unite}>
                {#each UNITES as u (u.nom)}<option value={u.nom}>{u.nom}</option>{/each}
              </select>
            </div>
          {/if}
          <div class="lim-act">
            {#if l.custom}<Bouton variante="discret" compact disabled={!!busy} onclick={() => reinitialiser(l)}>Valeur par défaut</Bouton>{/if}
          </div>
          {#if err}<span id="lim-err-{l.key}" class="lim-err">{err}</span>{/if}
        </div>
      </li>
    {:else}<li><Attente texte="Lecture des limites…" erreur={erreurLecture} reessayer={charger} /></li>{/each}
  </ul>
  {#if modifiees.length}
    <BarreActions active message={pluriel(modifiees.length, 'limite modifiée', 'limites modifiées')}>
      <Bouton variante="contour" disabled={!!busy} onclick={annuler}>Annuler</Bouton>
      <Bouton type="submit" occupe={busy === 'tout'} disabled={!!busy || fautive}>Enregistrer</Bouton>
    </BarreActions>
  {/if}
  </form>
</section>

<style>
  .adm-card { display: flex; flex-direction: column; gap: 12px; min-width: 0; }
  .adm-card > p { margin: 0; }
  .lim-usage { display: flex; flex-direction: column; gap: 4px; max-width: 420px; }
  .lim-usage b { font-family: var(--f-titre); font-size: 24px; letter-spacing: -0.03em; }
  .lim-usage b .v-mute { font-size: 15px; font-weight: 500; letter-spacing: 0; }
  .lim-liste { list-style: none; margin: 0; padding: 0; }
  .lim-liste > li { border-bottom: 1px solid var(--trait); }
  .lim-liste > li:last-child { border-bottom: 0; }
  .lim-ligne { display: grid; grid-template-columns: minmax(0, 1fr) auto auto; align-items: center; gap: 4px 14px; padding: 12px 0; }
  .lim-t { display: flex; flex-wrap: wrap; align-items: baseline; gap: 2px 8px; min-width: 0; }
  .lim-t .v-note { flex-basis: 100%; }
  .lim-champ { display: flex; gap: 6px; }
  .lim-champ input { width: 7rem; height: 36px; text-align: right; }
  .lim-champ select { width: 4.5rem; height: 36px; }
  .lim-act { display: flex; justify-content: flex-end; gap: 6px; flex-wrap: wrap; }
  .lim-echec { grid-column: 1 / -1; order: 1; }
  .lim-err { grid-column: 2 / -1; color: var(--danger); font-size: 14px; }
  @media (max-width: 720px) {
    .lim-ligne { grid-template-columns: minmax(0, 1fr) auto; }
    .lim-t { grid-column: 1 / -1; }
    .lim-err { grid-column: 1 / -1; }
    .lim-echec { order: 0; }
  }
</style>
