import { confirmer, saisir } from '@plbls/ui-svelte'

export async function demanderTitre(titre: string): Promise<string | null> {
  const t = (await saisir({ titre: 'Renommer le voyage', saisie: { label: 'Titre', valeur: titre }, action: 'Renommer' }))?.trim().slice(0, 120)
  return t && t !== titre ? t : null
}

export const confirmerSuppression = (titre: string) => confirmer({
  titre: `Supprimer « ${titre} » ?`,
  message: 'Le voyage, ses étapes et sa feuille de route hors ligne seront effacés. Les cartes déjà envoyées ne s’ouvriront plus.',
  action: 'Supprimer',
  destructif: true,
})
