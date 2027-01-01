<script lang="ts">
  import { Attente, Bouton, confirmer, Icon } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { messageOf, notify } from '$socle/lib/ui'
  import { quand } from '../lib/acces.svelte'
  import { appareilIci, listerAppareils, retirerAppareil, type Appareil } from '../lib/appli'

  let appareils = $state.raw<Appareil[] | null>(null)
  let erreur = $state('')
  let occupe = $state('')

  async function lire() {
    erreur = ''
    try { appareils = await listerAppareils() } catch (e) { erreur = messageOf(e, 'Impossible de lire cette liste pour le moment.') }
  }
  async function retirer(a: Appareil) {
    if (!(await confirmer({ titre: `Retirer ${a.name} ?`, message: 'Son empreinte n’ouvrira plus Tanière. Il faudra le mot de passe et le code pour l’ajouter de nouveau.', action: 'Retirer', destructif: true }))) return
    occupe = a.id
    try { await retirerAppareil(a.id); await lire() } catch (e) { notify.error(e, 'Ce téléphone n’a pas pu être retiré.') } finally { occupe = '' }
  }
  onMount(() => void lire())
</script>

<section class="ad-col" aria-labelledby="reg-telephones">
  <h2 class="ad-h" id="reg-telephones">Téléphones</h2>
  <p class="ad-doux">Ils ouvrent Tanière avec l’empreinte, ou leur code de déverrouillage. Retire tout de suite un téléphone perdu.</p>
  {#if appareils}
    <ul class="ad-carte">
      {#each appareils as a (a.id)}
        <li class="ad-l"><span class="ad-ic"><Icon name="mobile" size={18} /></span><span class="t"><b>{a.name}</b><small>{a.id === appareilIci() ? 'Ce téléphone · ' : ''}Ajouté le {quand(a.created_at)}{a.used_at ? ` · utilisé le ${quand(a.used_at)}` : ''}</small></span><Bouton variante="contour" compact occupe={occupe === a.id} onclick={() => retirer(a)}>Retirer</Bouton></li>
      {:else}<li class="ad-l ad-doux">Aucun téléphone. Il s’ajoute depuis l’appli Android, au premier déverrouillage par le code.</li>{/each}
    </ul>
  {:else}<Attente {erreur} reessayer={lire} />{/if}
</section>
