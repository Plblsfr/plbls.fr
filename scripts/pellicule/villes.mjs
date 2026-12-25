#!/usr/bin/env node
import { writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { resolve } from 'node:path'

const source = process.argv[2]
if (!source) throw new Error('usage : node scripts/pellicule/villes.mjs <dossier du paquet all-the-cities@3.1.0, avec ses dépendances>')
const villes = createRequire(import.meta.url)(resolve(source))

const FRANCAIS = {
  AT: { Vienna: 'Vienne' },
  BE: { Brussels: 'Bruxelles', Antwerpen: 'Anvers', Brugge: 'Bruges', Gent: 'Gand', Mechelen: 'Malines' },
  CH: { Genève: 'Genève', Bern: 'Berne', Basel: 'Bâle', Zürich: 'Zurich', Luzern: 'Lucerne' },
  CN: { Beijing: 'Pékin' },
  CZ: { Prague: 'Prague' },
  DE: { München: 'Munich', Köln: 'Cologne', 'Frankfurt am Main': 'Francfort', Hamburg: 'Hambourg', Nürnberg: 'Nuremberg', Aachen: 'Aix-la-Chapelle' },
  DK: { Copenhagen: 'Copenhague' },
  DZ: { Algiers: 'Alger' },
  EG: { Cairo: 'Le Caire', Luxor: 'Louxor' },
  ES: { Sevilla: 'Séville', Valencia: 'Valence', Córdoba: 'Cordoue', Granada: 'Grenade', Zaragoza: 'Saragosse', 'San Sebastián': 'Saint-Sébastien', Pamplona: 'Pampelune', Barcelona: 'Barcelone' },
  GB: { London: 'Londres', Edinburgh: 'Édimbourg', Dover: 'Douvres' },
  GR: { Athens: 'Athènes' },
  IT: { Rome: 'Rome', Venice: 'Venise', Florence: 'Florence', Naples: 'Naples', Milan: 'Milan', Turin: 'Turin', Genoa: 'Gênes' },
  KR: { Seoul: 'Séoul' },
  MA: { Marrakesh: 'Marrakech', Tangier: 'Tanger', Fès: 'Fès' },
  NL: { 'The Hague': 'La Haye' },
  PL: { Warsaw: 'Varsovie', Kraków: 'Cracovie' },
  PT: { Lisbon: 'Lisbonne' },
  RO: { Bucharest: 'Bucarest' },
  RU: { Moscow: 'Moscou', 'Saint Petersburg': 'Saint-Pétersbourg' },
  RS: { Belgrade: 'Belgrade' },
  US: { 'New Orleans': 'La Nouvelle-Orléans' },
  ZA: { 'Cape Town': 'Le Cap' },
}

const ECARTES = new Set(['PPLA5', 'PPLCH', 'PPLH', 'PPLQ', 'PPLW', 'PPLX'])
const lignes = []
const codes = new Set()
for (const v of villes) {
  if (ECARTES.has(v.featureCode)) continue
  const [lon, lat] = v.loc.coordinates
  codes.add(v.country)
  lignes.push([lat.toFixed(4), lon.toFixed(4), (Math.sqrt(v.population) / 300).toFixed(1), FRANCAIS[v.country]?.[v.name] ?? v.name, v.country].join('\t'))
}

const noms = new Intl.DisplayNames(['fr'], { type: 'region' })
const sortie = (nom) => new URL(`../../api/pellicule/${nom}`, import.meta.url)
writeFileSync(sortie('villes.tsv'), `${lignes.join('\n')}\n`)
writeFileSync(sortie('pays.tsv'), `${[...codes].sort().map((c) => `${c}\t${noms.of(c)}`).join('\n')}\n`)
console.log(`${lignes.length} villes, ${codes.size} pays`)
