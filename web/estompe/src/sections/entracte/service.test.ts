import { describe, expect, it } from 'vitest'
import { repriseFilm } from './service'

describe('reprendre un film', () => {
  it('ne propose rien sans rien à reprendre', () => {
    expect(repriseFilm(undefined)).toBeUndefined()
  })
})
