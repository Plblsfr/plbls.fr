<script lang="ts">
  import { Alerte, Attente, Bouton, BoutonIcone, ChampRecherche, confirmer, EtatVide, Icon, menuFrom, octets, pluriel, saisir, sansAccents, Segments } from '@plbls/ui-svelte'
  import { completerEntete } from '$socle/lib/entete.svelte'
  import ListeFiche from '../components/ListeFiche.svelte'
  import LogoService from '../components/LogoService.svelte'
  import { hrefs, type Lieu as Ici, router } from '../lib/route.svelte'
  import Colonnes from '../sections/postgres/Colonnes.svelte'
  import Essai from '../sections/postgres/Essai.svelte'
  import { etat, faire } from '../sections/postgres/etat.svelte'
  import { type Base, colonneVide, GENRES, ordres, type Schema, type Serveur } from '../sections/postgres/postgres'
  import Requete from '../sections/postgres/Requete.svelte'
  import VueTable from '../sections/postgres/VueTable.svelte'
  import '../sections/postgres/postgres.css'

  let { ici }: { ici: Ici } = $props()
  const premier = $derived(etat.serveurs?.find((s) => s.databases.length))
  const l = $derived({ serveur: ici.onglet || (premier?.name ?? ''), base: ici.id || (premier?.databases[0].name ?? ''), schema: ici.detail, table: ici.suite })
  const vue = $derived(router.parametre('vue'))
  const serveur = $derived(etat.serveurs?.find((s) => s.name === l.serveur))
  const ouverte = $derived(serveur?.databases.find((b) => b.name === l.base))
  const cle = $derived(`${l.serveur}/${l.base}`)
  let q = $state('')
  let nouvelle = $state('')
  const vus = $derived((etat.schemas ?? []).map((s) => ({ ...s, tables: s.tables.filter((t) => sansAccents(t.name).includes(sansAccents(q))) })).filter((s) => !q || s.tables.length))

  const relire = () => Promise.all([etat.lireServeurs(), l.base && etat.lireSchemas(l.serveur, l.base)])
  void etat.lireServeurs()
  $effect(() => { void cle; q = ''; if (l.base) void etat.lireSchemas(l.serveur, l.base) })
  completerEntete(() => (l.table ? { titre: l.base, detail: l.serveur, retour: { label: l.base, href: hrefs.base(l.serveur, l.base) } } : {}))

  const demander = async (titre: string, action: string, valeur = '', message?: string) => {
    const nom = (await saisir({ titre, message, action, saisie: { label: 'Nom', valeur, requis: 'nom' } }))?.trim()
    return nom && nom !== valeur ? nom : null
  }
  const agir = async (serveur: string, base: string, sql: string, dit: string, vers?: string) => {
    if (!(await faire(serveur, base, sql, dit))) return
    await etat.lireServeurs()
    if (vers) router.remplacer(vers)
    else await etat.lireSchemas(l.serveur, l.base)
  }
  const RENOMMER = 'Un service qui utilise l’ancien nom ne marchera plus.'

  async function creerBase(s: Serveur) {
    const nom = await demander(`Nouvelle base sur ${s.name}`, 'Créer')
    if (nom) await agir(s.name, s.base, ordres.creerBase(nom), `Base ${nom} créée`, hrefs.base(s.name, nom))
  }
  const menuBase = (el: HTMLElement, s: Serveur, b: Base) => menuFrom(el, [
    { label: 'Renommer', run: async () => { const nom = await demander(`Renommer ${b.name}`, 'Renommer', b.name, RENOMMER); if (nom) await agir(s.name, s.base, ordres.renommerBase(b.name, nom), 'Base renommée', hrefs.base(s.name, nom)) } },
    { label: 'Supprimer', danger: true, sep: true, run: async () => {
      if (await confirmer({ titre: `Supprimer la base ${b.name} ?`, message: 'Toutes ses tables et leurs données disparaissent. Tanière n’en garde aucune copie.', action: 'Supprimer', destructif: true, saisie: { label: 'Écris le nom de la base', exiger: b.name } })) await agir(s.name, s.base, ordres.supprimerBase(b.name), 'Base supprimée', hrefs.page('bases'))
    } },
  ])
  const menuSchema = (el: HTMLElement, s: Schema) => menuFrom(el, [
    { label: 'Nouvelle table', run: () => (nouvelle = s.name) },
    { label: 'Renommer', run: async () => { const nom = await demander(`Renommer ${s.name}`, 'Renommer', s.name, RENOMMER); if (nom) await agir(l.serveur, l.base, ordres.renommerSchema(s.name, nom), 'Schéma renommé') } },
    { label: 'Supprimer', danger: true, sep: true, run: async () => {
      if (await confirmer({ titre: `Supprimer le schéma ${s.name} ?`, message: `${s.tables.length ? `Il contient ${pluriel(s.tables.length, 'table')}, supprimées avec lui.` : 'Il ne contient aucune table.'} Tanière n’en garde aucune copie.`, action: 'Supprimer', destructif: true, saisie: { label: 'Écris le nom du schéma', exiger: s.name } })) await agir(l.serveur, l.base, ordres.supprimerSchema(s.name), 'Schéma supprimé')
    } },
  ])
  async function creerSchema() {
    const nom = await demander(`Nouveau schéma dans ${l.base}`, 'Créer')
    if (nom) await agir(l.serveur, l.base, ordres.creerSchema(nom), `Schéma ${nom} créé`)
  }
</script>

<div class="ad-page pg" class:pg-large={!!l.table}>
  {#if !l.table}
    <ListeFiche ouverte={!!ici.id} retour={{ label: 'Bases de données', href: hrefs.page('bases') }}>
      {#snippet gauche()}
        {#if !etat.serveurs}<Attente titre="Les bases ne sont pas disponibles" texte="Lecture des bases…" erreur={etat.erreur} reessayer={etat.lireServeurs} />
        {:else}
          <nav class="ad-col" aria-label="Liste des bases">
            {#each etat.serveurs as s (s.name)}
              <section class="ad-col pg-serveur" aria-label={s.name}>
                <div class="pg-schema"><h2 class="v-ell">{s.name}</h2>{#if !s.error}<BoutonIcone icone="plus" taille="sm" label="Nouvelle base sur {s.name}" titre="Nouvelle base" onclick={() => creerBase(s)} />{/if}</div>
                {#if s.error}<Alerte ton="danger" titre="Ce serveur ne s’ouvre pas">{s.error}</Alerte>
                {:else}<div class="ad-carte">{#each s.databases as b (b.name)}{@const ici = s.name === l.serveur && b.name === l.base}<a class="ad-l b" class:sel={ici} aria-current={ici ? 'page' : undefined} href={hrefs.base(s.name, b.name)}><LogoService nom={b.name} /><span class="t"><b>{b.name}</b></span><small>{octets(b.size ?? undefined)}</small></a>{/each}</div>{/if}
              </section>
            {/each}
          </nav>
        {/if}
      {/snippet}
      {#snippet droite()}
        {#if serveur && ouverte}
          <div class="ad-rang"><LogoService nom={ouverte.name} /><div class="ad-grow"><h2 class="ad-h">{ouverte.name}</h2><span class="ad-doux">{octets(ouverte.size ?? undefined)}, compte {ouverte.owner}</span></div><Bouton variante="contour" aria-haspopup="menu" aria-label="Actions sur {ouverte.name}" onclick={(e: MouseEvent) => menuBase(e.currentTarget as HTMLElement, serveur, ouverte)}>Actions</Bouton></div>
          <Segments label="Vue de la base" valeur={vue} onchange={(v: string) => router.regler({ vue: v })} options={[{ valeur: '', label: 'Tables' }, { valeur: 'sql', label: 'Requête SQL' }, { valeur: 'sauvegarde', label: 'Sauvegarde' }]} />
          {#if vue === 'sql'}{#key cle}<Requete serveur={l.serveur} base={l.base} change={relire} />{/key}
          {:else if vue === 'sauvegarde'}{#key l.serveur}<Essai serveur={l.serveur} />{/key}
          {:else if !etat.schemas}<Attente titre="Cette base ne s’ouvre pas" texte="Lecture de la base…" erreur={etat.erreurBase} reessayer={relire} />
          {:else}
            <div class="ad-rang"><div class="ad-grow"><ChampRecherche label="Chercher une table" bind:valeur={q} /></div><Bouton variante="contour" icone="plus" onclick={creerSchema}>Schéma</Bouton></div>
            {#each vus as s (s.name)}
              <section aria-label="Schéma {s.name}">
                <div class="pg-schema"><h3 class="v-ell">{s.name}</h3><BoutonIcone icone="more" taille="sm" label="Actions sur le schéma {s.name}" titre="Actions" aria-haspopup="menu" onclick={(e: MouseEvent) => menuSchema(e.currentTarget as HTMLElement, s)} /></div>
                {#if s.tables.length}<ul class="ad-carte pg-tables">{#each s.tables as t (t.name)}<li><a class="ad-l b" href={hrefs.base(l.serveur, l.base, s.name, t.name)}><Icon name={t.kind === 'v' || t.kind === 'm' ? 'oeil' : 'tableau'} size={18} /><b class="v-ell">{t.name}</b><small>{GENRES[t.kind] && t.kind !== 'p' ? GENRES[t.kind] : t.rows < 0 ? '' : pluriel(t.rows, 'ligne')}</small><small>{t.size ? octets(t.size) : ''}</small></a></li>{/each}</ul>
                {:else}<Bouton variante="lien" compact onclick={() => (nouvelle = s.name)}>Créer une table</Bouton>{/if}
              </section>
            {:else}<EtatVide discret>{q ? 'Aucune table à ce nom.' : 'Aucun schéma.'}</EtatVide>{/each}
          {/if}
        {:else if ici.id && etat.serveurs}<EtatVide icone="tableau">Cette base est introuvable.</EtatVide>{/if}
      {/snippet}
    </ListeFiche>
  {:else if !etat.schemas}<Attente titre="Cette base ne s’ouvre pas" texte="Lecture de la base…" erreur={etat.erreurBase} reessayer={relire} />
  {:else}
    <div class="ad-deux">
      <nav class="ad-col pg-liste" aria-label="Tables de {l.base}">
        <div class="ad-rang"><Bouton variante="contour" compact icone="codeligne" onclick={() => router.go(hrefs.requete(l.serveur, l.base))}>Requête SQL</Bouton><Bouton variante="discret" compact icone="plus" onclick={creerSchema}>Schéma</Bouton></div>
        <ChampRecherche label="Chercher une table" bind:valeur={q} />
        {#each vus as s (s.name)}
          <section aria-label="Schéma {s.name}">
            <div class="pg-schema"><h2 class="v-ell">{s.name}</h2><BoutonIcone icone="more" taille="sm" label="Actions sur le schéma {s.name}" titre="Actions" aria-haspopup="menu" onclick={(e: MouseEvent) => menuSchema(e.currentTarget as HTMLElement, s)} /></div>
            <ul>
              {#each s.tables as t (t.name)}
                <li><a class="pg-lien" href={hrefs.base(l.serveur, l.base, s.name, t.name)} aria-current={l.schema === s.name && l.table === t.name ? 'page' : undefined} title={`${t.name}, ${octets(t.size)}`}><Icon name={t.kind === 'v' || t.kind === 'm' ? 'oeil' : 'tableau'} size={16} /><span class="v-ell">{t.name}</span><small>{GENRES[t.kind] && t.kind !== 'p' ? 'vue' : t.rows < 0 ? '' : t.rows.toLocaleString('fr-FR')}</small></a></li>
              {:else}<li><Bouton variante="lien" compact onclick={() => (nouvelle = s.name)}>Créer une table</Bouton></li>{/each}
            </ul>
          </section>
        {:else}<EtatVide discret>{q ? 'Aucune table à ce nom.' : 'Aucun schéma.'}</EtatVide>{/each}
      </nav>
      <div class="ad-col pg-contenu">
        {#key `${cle}/${l.schema}/${l.table}`}<VueTable {l} />{/key}
      </div>
    </div>
  {/if}
</div>
{#if nouvelle}
  <Colonnes titre="Nouvelle table dans {nouvelle}" action="Créer la table" table depart={[{ ...colonneVide(), nom: 'id', type: 'bigint GENERATED ALWAYS AS IDENTITY', cle: true }, colonneVide()]} fermer={() => (nouvelle = '')} envoyer={async (colonnes, nom) => {
    const schema = nouvelle
    if (!(await faire(l.serveur, l.base, ordres.creerTable(schema, nom, colonnes), `Table ${nom} créée`))) return false
    void relire()
    router.go(hrefs.base(l.serveur, l.base, schema, nom))
    return true
  }} />
{/if}
