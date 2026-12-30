import { surcoucheOuverte } from '@plbls/ui-svelte'
import { MediaQuery } from 'svelte/reactivity'
import { prefs } from '../../socle/lib/prefs.svelte'

const large = typeof matchMedia === 'function' ? new MediaQuery('(min-width: 1181px)', true) : { current: true }

export const auClavier = () => typeof matchMedia === 'function' && matchMedia('(pointer: fine)').matches

export function placerCurseur(champ: HTMLElement | undefined, partout = false) {
  if (champ && (partout || auClavier()) && !surcoucheOuverte()) champ.focus({ preventScroll: true })
}

class Colonne {
  private superposee = $state(false)

  get large() { return large.current }
  get ouverte() { return large.current ? prefs.iaReglages : this.superposee }

  regler(ouverte: boolean) {
    if (large.current) {
      prefs.iaReglages = ouverte
      prefs.save()
    } else this.superposee = ouverte
  }

  replier() { this.superposee = false }
}

export const colonne = new Colonne()
