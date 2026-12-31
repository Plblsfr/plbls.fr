interface Pont { wayland: boolean; kde: boolean; ecouter(nom: string, rappel: (donnees: never) => void): () => void }

const pont = (window as unknown as { plblsLinux: Pont }).plblsLinux

export const { wayland, kde } = pont
export const ecouter = <T>(nom: string, rappel: (donnees: T) => void) => pont.ecouter(nom, rappel as (donnees: never) => void)
