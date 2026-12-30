interface Proposition extends Event { prompt: () => Promise<unknown> }

class Installation {
  private proposition = $state.raw<Proposition | null>(null)

  get possible() { return this.proposition !== null }

  suivre() {
    addEventListener('beforeinstallprompt', (e) => { e.preventDefault(); this.proposition = e as Proposition })
    addEventListener('appinstalled', () => { this.proposition = null })
  }
  async proposer() {
    const p = this.proposition
    this.proposition = null
    await p?.prompt()
  }
}
export const installation = new Installation()
