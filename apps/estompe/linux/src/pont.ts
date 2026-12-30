interface Pont { ecouter(nom: string, rappel: (donnees: never) => void): () => void }

export const ecouter = <T>(nom: string, rappel: (donnees: T) => void) => (window as unknown as { plblsLinux: Pont }).plblsLinux.ecouter(nom, rappel as (donnees: never) => void)
