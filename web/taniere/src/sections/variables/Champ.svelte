<script lang="ts">
  import { Bouton, BoutonIcone, Puce, Segments } from '@plbls/ui-svelte'
  import type { Snippet } from 'svelte'
  import { etat } from './etat.svelte'
  import { GENRES, generer, type Tirage } from './variables'

  let { nom, valeur, secret, indice = 'valeur', generable = false, classe = '', voir, ecrire, onentree, onechap, children }: {
    nom: string; valeur: string; secret: boolean; indice?: string; generable?: boolean; classe?: string
    voir?: () => Promise<unknown>; ecrire: (v: string) => void; onentree: () => void; onechap: () => void; children?: Snippet
  } = $props()

  let vu = $state(false)
  let ouvert = $state(false)
  const t = $derived(etat.tirages[nom] ?? null)
  const tirer = (change: Partial<Tirage> = {}) => { ouvert = true; ecrire(generer(etat.tirer(nom, change))) }
  async function oeil() {
    if (!vu && !valeur && voir) await voir()
    vu = !vu
  }
  function touche(e: KeyboardEvent) {
    if (e.key === 'Enter') { e.preventDefault(); onentree() }
    else if (e.key === 'Escape') { e.preventDefault(); onechap() }
  }
</script>

<div class="vr-champ">
  <input class="plbls-input {classe}" class:vr-cache={secret && !vu} aria-label="Valeur" autocomplete="off" autocapitalize="off" spellcheck="false" placeholder={indice} value={valeur} oninput={(e) => ecrire(e.currentTarget.value.replace(/[\r\n]/g, ''))} onkeydown={touche} />
  {#if secret}<BoutonIcone icone={vu ? 'oeil-barre' : 'oeil'} label={vu ? 'Cacher la valeur' : 'Voir la valeur'} actif={vu} onclick={oeil} />{/if}
</div>
{#if generable || children}
  <div class="ad-rang">
    {#if generable}<Bouton variante="rose" icone="actualise" onclick={() => tirer()}>{ouvert ? 'Un autre' : 'Générer'}</Bouton>{/if}
    {@render children?.()}
  </div>
{/if}
{#if generable && ouvert && t}
  <div class="vr-tirage">
    <Segments label="Type de secret" apparence="puces" valeur={t.genre} options={GENRES} onchange={(genre) => tirer({ genre })} />
    {#if t.genre !== 'uuid'}<label class="vr-longueur"><span><b>{t.longueur}</b> {t.genre === 'b64' ? 'octets' : 'caractères'}</span><input type="range" min="16" max="128" step="8" value={t.longueur} oninput={(e) => tirer({ longueur: Number(e.currentTarget.value) })} /></label>{/if}
    {#if t.genre === 'alnum'}<div class="ad-rang"><Puce actif={t.symboles} onclick={() => tirer({ symboles: !t.symboles })}>Avec des symboles</Puce><Puce actif={t.lisible} onclick={() => tirer({ lisible: !t.lisible })}>Sans 0 O 1 l I</Puce></div>{/if}
  </div>
{/if}
