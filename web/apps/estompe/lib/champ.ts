export function ajusterHauteur(champ: HTMLTextAreaElement, max: number) {
  champ.style.height = 'auto'
  champ.style.height = `${Math.min(champ.scrollHeight, max)}px`
}
