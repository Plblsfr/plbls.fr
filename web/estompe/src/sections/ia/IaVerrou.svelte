<script lang="ts">
  import { Alerte, Bouton, Icon, confirmer } from '@plbls/ui-svelte'
  import { pinValide } from './ia'
  import { ia, texteErreur } from './ia.svelte'

  const creation = $derived(!ia.etat?.configure)
  let pin = $state('')
  let confirmation = $state('')
  let erreur = $state('')
  let occupe = $state(false)

  async function valider(e: SubmitEvent) {
    e.preventDefault()
    erreur = ''
    if (!pinValide(pin)) return void (erreur = 'Le code PIN compte de 6 à 12 chiffres.')
    if (creation && pin !== confirmation) return void (erreur = 'Les deux codes ne correspondent pas.')
    occupe = true
    try {
      await ia.ouvrir(pin, creation)
    } catch (err) {
      erreur = texteErreur(err)
      pin = ''
    } finally {
      occupe = false
      confirmation = ''
    }
  }

  async function oublie() {
    const ok = await confirmer({
      titre: 'Tout effacer et recommencer',
      message: 'Sans le code PIN, les discussions et les images de l’espace IA sont illisibles. Les effacer définitivement pour choisir un nouveau code ? Les modèles téléchargés sont gardés.',
      action: 'Tout effacer',
      destructif: true,
    })
    if (!ok) return
    try {
      await ia.effacer()
      pin = ''
      erreur = ''
    } catch (err) {
      erreur = texteErreur(err)
    }
  }
</script>

<div class="acces">
  <form class="acces-carte" onsubmit={valider}>
    <span class="acces-pastille" aria-hidden="true"><Icon name="cadenas" size={22} /></span>
    <h1>{creation ? 'Choisis ton code' : 'IA locale'}</h1>
    <p class="v-note">
      {#if creation}
        Tout reste sur cet appareil : discussions, fichiers et images sont chiffrés avec ce code. Rien n’est envoyé au serveur d’Estompe.
        <strong>Sans ce code, ces données sont perdues.</strong>
      {:else}
        Saisis ton code PIN pour ouvrir l’espace IA.
      {/if}
    </p>
    <div class="plbls-field">
      <label class="plbls-field__label" for="ia-pin">Code PIN (6 à 12 chiffres)</label>
      <input id="ia-pin" class="plbls-input" type="password" inputmode="numeric" autocomplete="off" maxlength="12" bind:value={pin} disabled={occupe} />
    </div>
    {#if creation}
      <div class="plbls-field">
        <label class="plbls-field__label" for="ia-pin2">Confirmer le code</label>
        <input id="ia-pin2" class="plbls-input" type="password" inputmode="numeric" autocomplete="off" maxlength="12" bind:value={confirmation} disabled={occupe} />
      </div>
    {/if}
    {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
    <Bouton type="submit" bloc occupe={occupe}>{creation ? 'Créer l’espace IA' : 'Déverrouiller'}</Bouton>
    {#if !creation}<Bouton variante="lien" onclick={oublie}>Code oublié ?</Bouton>{/if}
  </form>
</div>
