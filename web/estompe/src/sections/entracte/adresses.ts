const suite = (...parts: (string | number | undefined)[]) => parts.filter((p) => p !== undefined && p !== '').map((p) => '/' + encodeURIComponent(p!)).join('')

export const hrefFilms = (section?: string, id?: string, detail?: string | number) => `#/films${suite(section, id, detail)}`
