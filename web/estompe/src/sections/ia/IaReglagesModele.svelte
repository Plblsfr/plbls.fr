<script lang="ts">
  import { untrack } from 'svelte'
  import { Bouton, Interrupteur } from '@plbls/ui-svelte'
  import { TYPES_CACHE, conseilPour, type ReglagesModele } from './ia'
  import { ia, texteErreur } from './ia.svelte'

  let { fichier, onerreur }: { fichier: string; onerreur: (m: string) => void } = $props()

  let r = $state<ReglagesModele>(untrack(() => ia.reglagesModele(fichier)))
  let ouvert = $state(false)
  const conseil = $derived(conseilPour(fichier))
  const personnalise = $derived(!!ia.index.reglagesModeles?.[fichier])

  $effect(() => {
    const f = fichier
    untrack(() => (r = ia.reglagesModele(f)))
  })

  const enregistrer = () => ia.enregistrerReglagesModele(fichier, $state.snapshot(r) as ReglagesModele).catch((e) => onerreur(texteErreur(e)))
  const entier = (v: string) => (v.trim() === '' ? null : Math.max(0, Math.round(Number(v))))
  const decimal = (v: string) => (v.trim() === '' || !Number.isFinite(Number(v)) ? null : Number(v))

  function appliquerConseil() {
    if (!conseil) return
    r = { ...r, moteur: { ...r.moteur, ...conseil.reglages.moteur }, echantillonnage: { ...r.echantillonnage, ...conseil.reglages.echantillonnage } }
    void enregistrer()
  }

  async function reinitialiser() {
    await ia.enregistrerReglagesModele(fichier, null).catch((e) => onerreur(texteErreur(e)))
    r = ia.reglagesModele(fichier)
  }
</script>

{#snippet nombre(id: string, label: string, valeur: number | null, maj: (v: number | null) => void, lire: (v: string) => number | null, aide: string, pas = 1)}
  <div class="plbls-field">
    <label class="plbls-field__label" for={id}>{label}</label>
    <input {id} class="plbls-input" type="number" min="0" step={pas} placeholder="Automatique" value={valeur ?? ''} oninput={(e) => maj(lire(e.currentTarget.value))} onchange={enregistrer} />
    {#if aide}<span class="v-note">{aide}</span>{/if}
  </div>
{/snippet}

<section>
  <div class="ia-ligne"><h2>Moteur et échantillonnage</h2>{#if personnalise}<span class="v-tag">Personnalisé</span>{/if}</div>
  {#if conseil}
    <p class="ia-detail">Réglages conseillés pour {conseil.nom} : {conseil.note}</p>
    <Bouton variante="contour" compact icone="etincelle" onclick={appliquerConseil}>Appliquer les réglages conseillés</Bouton>
  {/if}
  <Bouton variante="discret" compact icone={ouvert ? 'bas' : 'droite'} aria-expanded={ouvert} onclick={() => (ouvert = !ouvert)}>{ouvert ? 'Masquer les réglages avancés' : 'Réglages avancés de ce modèle'}</Bouton>
  {#if ouvert}
    <span class="v-note">Propres à ce modèle. Un changement du moteur le relance au message suivant. Vide : llama.cpp choisit seul (--fit place les couches et les experts selon la mémoire).</span>
    <h2>Mémoire et carte graphique</h2>
    {@render nombre('ia-ngl', 'Couches sur la carte graphique (-ngl)', r.moteur.couches_gpu, (v) => (r.moteur.couches_gpu = v), entier, '999 : toutes.')}
    <Interrupteur checked={r.moteur.tous_experts_cpu} onchange={(c) => { r.moteur.tous_experts_cpu = c; void enregistrer() }}>Tous les experts MoE sur le processeur (--cpu-moe)</Interrupteur>
    {#if !r.moteur.tous_experts_cpu}
      {@render nombre('ia-moe', 'Couches d’experts sur le processeur (--n-cpu-moe)', r.moteur.experts_cpu, (v) => (r.moteur.experts_cpu = v), entier, 'Modèles MoE : les experts des N premières couches restent en mémoire vive. Augmente N si la carte graphique manque de mémoire.')}
    {/if}
    <div class="plbls-field">
      <label class="plbls-field__label" for="ia-ot">Placement de tenseurs (-ot), un par ligne</label>
      <textarea id="ia-ot" class="plbls-input plbls-textarea" rows="2" spellcheck="false" placeholder="per_layer_token_embd=CPU" value={r.moteur.tenseurs.join('\n')} oninput={(e) => (r.moteur.tenseurs = e.currentTarget.value.split('\n').map((l) => l.trim()).filter(Boolean))} onchange={enregistrer}></textarea>
      <span class="v-note">Forme motif=appareil, par exemple <code>ffn_.*_exps=CPU</code>.</span>
    </div>
    <div class="plbls-field">
      <label class="plbls-field__label" for="ia-ctk">Cache K / V</label>
      <div class="ia-paire">
        <select id="ia-ctk" class="plbls-input plbls-select" aria-label="Type du cache K" bind:value={r.moteur.cache_k} onchange={enregistrer}>
          <option value={null}>K : auto</option>
          {#each TYPES_CACHE as t (t)}<option value={t}>K : {t}</option>{/each}
        </select>
        <select class="plbls-input plbls-select" aria-label="Type du cache V" bind:value={r.moteur.cache_v} onchange={enregistrer}>
          <option value={null}>V : auto</option>
          {#each TYPES_CACHE as t (t)}<option value={t}>V : {t}</option>{/each}
        </select>
      </div>
      <span class="v-note">q8_0 divise par deux la mémoire du contexte, avec peu de perte.</span>
    </div>
    <div class="plbls-field">
      <label class="plbls-field__label" for="ia-fa">Attention flash (-fa)</label>
      <select id="ia-fa" class="plbls-input plbls-select" bind:value={r.moteur.flash} onchange={enregistrer}>
        <option value={null}>Automatique</option>
        <option value="on">Activée</option>
        <option value="off">Désactivée</option>
      </select>
    </div>
    <Interrupteur checked={r.moteur.sans_mmap} onchange={(c) => { r.moteur.sans_mmap = c; void enregistrer() }}>Charger le fichier en entier plutôt que le projeter (--no-mmap)</Interrupteur>
    <Interrupteur checked={r.moteur.mlock} onchange={(c) => { r.moteur.mlock = c; void enregistrer() }}>Garder le modèle en mémoire vive (--mlock)</Interrupteur>
    <h2>Calcul</h2>
    {@render nombre('ia-fils', 'Fils du processeur (-t)', r.moteur.fils, (v) => (r.moteur.fils = v), entier, '')}
    {@render nombre('ia-lot', 'Taille de lot (-b)', r.moteur.lot, (v) => (r.moteur.lot = v), entier, '')}
    {@render nombre('ia-ulot', 'Taille de micro-lot (-ub)', r.moteur.micro_lot, (v) => (r.moteur.micro_lot = v), entier, 'Plus grand : lecture du message plus rapide, plus de mémoire.')}
    <div class="plbls-field">
      <label class="plbls-field__label" for="ia-args">Options supplémentaires de llama-server</label>
      <input id="ia-args" class="plbls-input" spellcheck="false" placeholder="--spec-type draft-mtp --spec-draft-n-max 2" bind:value={r.moteur.supplementaires} onchange={enregistrer} />
      <span class="v-note">Séparées par des espaces, sans guillemets. Adresse, port, clé et modèle restent fixés par Plbls.</span>
    </div>
    <h2>Échantillonnage</h2>
    <div class="plbls-field">
      <label class="plbls-field__label" for="ia-reflexion">Réflexion</label>
      <select id="ia-reflexion" class="plbls-input plbls-select" bind:value={r.echantillonnage.reflexion} onchange={enregistrer}>
        <option value={null}>Selon le modèle</option>
        <option value={true}>Activée</option>
        <option value={false}>Désactivée</option>
      </select>
    </div>
    {@render nombre('ia-topp', 'Top-p', r.echantillonnage.top_p, (v) => (r.echantillonnage.top_p = v), decimal, '', 0.05)}
    {@render nombre('ia-topk', 'Top-k', r.echantillonnage.top_k, (v) => (r.echantillonnage.top_k = v), entier, '')}
    {@render nombre('ia-minp', 'Min-p', r.echantillonnage.min_p, (v) => (r.echantillonnage.min_p = v), decimal, '', 0.01)}
    {@render nombre('ia-rep', 'Pénalité de répétition', r.echantillonnage.repeat_penalty, (v) => (r.echantillonnage.repeat_penalty = v), decimal, '', 0.05)}
    {@render nombre('ia-pres', 'Pénalité de présence', r.echantillonnage.presence_penalty, (v) => (r.echantillonnage.presence_penalty = v), decimal, '', 0.1)}
    {@render nombre('ia-max', 'Longueur maximale de la réponse (jetons)', r.echantillonnage.max_tokens, (v) => (r.echantillonnage.max_tokens = v), entier, '')}
    {#if personnalise}<Bouton variante="contour" compact onclick={reinitialiser}>Réinitialiser ce modèle</Bouton>{/if}
  {/if}
</section>

<style>
  .ia-paire { display: flex; gap: 8px; }
  .ia-paire select { flex: 1; min-width: 0; }
</style>
