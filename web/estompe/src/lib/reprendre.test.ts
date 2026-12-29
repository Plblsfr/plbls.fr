import { describe, expect, it } from 'vitest'
import { repriseFilm } from './reprendre.svelte'

describe('reprendre', () => {
  it('ne propose rien sans rien à reprendre', () => {
    expect(repriseFilm(undefined)).toBeUndefined()
  })
})
