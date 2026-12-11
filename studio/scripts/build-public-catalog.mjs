#!/usr/bin/env node
/**
 * Genera `app/data/public-deliverables.json` con los entregables publicados.
 *
 * El Hub importa únicamente este archivo para que el bundle estático no incluya
 * títulos, resúmenes ni slugs de borradores. El catálogo completo sigue en
 * `deliverables.json` y lo usa el Studio privado.
 *
 * Uso: `pnpm catalog:public` (lo ejecuta también `pnpm generate`).
 */
import { readFile, writeFile } from 'node:fs/promises'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))

export const DEFAULT_CATALOG_PATH = resolve(here, '../app/data/deliverables.json')
export const DEFAULT_PUBLIC_PATH = resolve(here, '../app/data/public-deliverables.json')

/**
 * Campos que pueden viajar al bundle público. Ni checklist ni estado interno
 * de revisión se exponen en el Hub.
 */
const PUBLIC_FIELDS = ['slug', 'title', 'summary', 'kind', 'status']

/**
 * Filtra el catálogo completo y devuelve una serialización estable.
 * @param {Array<Record<string, unknown>>} catalog
 * @returns {string}
 */
export function buildPublicCatalogJson(catalog) {
  const published = catalog
    .filter((entry) => entry.status === 'published')
    .map((entry) => Object.fromEntries(PUBLIC_FIELDS.map((field) => [field, entry[field]])))
  return `${JSON.stringify(published, null, 2)}\n`
}

async function main() {
  const catalogPath = process.argv[2] ? resolve(process.argv[2]) : DEFAULT_CATALOG_PATH
  const outputPath = process.argv[3] ? resolve(process.argv[3]) : DEFAULT_PUBLIC_PATH

  const catalog = JSON.parse(await readFile(catalogPath, 'utf8'))
  if (!Array.isArray(catalog)) {
    throw new TypeError('deliverables.json debe contener un array')
  }

  const json = buildPublicCatalogJson(catalog)
  await writeFile(outputPath, json, 'utf8')

  const published = JSON.parse(json).length
  process.stdout.write(`catalogo publico: ${published}/${catalog.length} entregables -> ${outputPath}\n`)
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  await main()
}
