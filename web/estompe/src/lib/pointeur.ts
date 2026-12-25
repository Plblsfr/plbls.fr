const repond = (question: string) => typeof matchMedia === 'function' && matchMedia(question).matches

export const auDoigt = () => repond('(pointer: coarse)')
export const aLaSouris = () => repond('(hover: hover) and (pointer: fine)')
