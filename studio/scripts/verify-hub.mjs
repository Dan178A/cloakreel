#!/usr/bin/env node
/**
 * Verifica que la salida estática del Hub solo contenga entregables publicados.
 *
 * Se ejecuta después de `pnpm generate` (CI y local). Falla con exit code 1 si:
 * - el título o el slug de un entregable `draft`/`ready` aparece en cualquier
 *   archivo del export (HTML, JS, JSON, CSS...);
 * - existe la ruta privada `/studio`;
 * - falta la página de un entregable publicado.
 */
import { existsSync } from 'node:fs'
import { readdir, readFile } from 'node:fs/promises'
import { extname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = fileURLToPath(new URL('.', import.meta.url))
const catalogPath = resolve(here, '../app/data/deliverables.json')
const publicCatalogPath = resolve(here, '../app/data/public-deliverables.json')
const outputDir = resolve(process.argv[2] ?? resolve(here, '../.output/public'))

const TEXT_EXTENSIONS = new Set(['.html', '.js', '.mjs', '.json', '.css', '.txt', '.xml', '.svg'])

/** @param {string} directory @returns {Promise<string[]>} */
async function walk(directory) {
  const entries = await readdir(directory, { withFileTypes: true })
  const files = []
  for (const entry of entries) {
    const full = join(directory, entry.name)
    if (entry.isDirectory()) {
      files.push(...(await walk(full)))
    } else {
      files.push(full)
    }
  }
  return files
}

const catalog = JSON.parse(await readFile(catalogPath, 'utf8'))
const publicCatalog = JSON.parse(await readFile(publicCatalogPath, 'utf8'))
const published = catalog.filter((entry) => entry.status === 'published')
const hidden = catalog.filter((entry) => entry.status !== 'published')

if (!existsSync(outputDir)) {
  console.error(`verify-hub: no existe la salida generada en ${outputDir}`)
  process.exit(1)
}

const files = await walk(outputDir)
const textFiles = files.filter((file) => TEXT_EXTENSIONS.has(extname(file).toLowerCase()))
const contents = await Promise.all(
  textFiles.map(async (file) => ({
    file,
    text: await readFile(file, 'utf8'),
  })),
)
const allText = contents.map((entry) => entry.text).join('\n')
const relativeFiles = files.map((file) => file.slice(outputDir.length).replace(/\\/g, '/'))

const errors = []

for (const entry of hidden) {
  for (const needle of [entry.title, entry.slug]) {
    if (allText.includes(needle)) {
      const offenders = contents
        .filter((candidate) => candidate.text.includes(needle))
        .map((candidate) => candidate.file.slice(outputDir.length))
      errors.push(
        `el entregable no publicado «${entry.slug}» aparece en la salida (${needle}) en: ${offenders.join(', ')}`,
      )
    }
  }
}

if (publicCatalog.some((entry) => entry.status !== 'published')) {
  errors.push('public-deliverables.json contiene entregables que no están publicados')
}
if (publicCatalog.some((entry) => 'checklist' in entry)) {
  errors.push('public-deliverables.json expone el checklist interno')
}

if (relativeFiles.some((file) => file.startsWith('/studio/') || file === '/studio')) {
  errors.push('la salida contiene la ruta privada /studio')
}

for (const entry of published) {
  const expected = resolve(outputDir, 'hub', entry.slug, 'index.html')
  if (!existsSync(expected)) {
    errors.push(`falta la página del entregable publicado «${entry.slug}»`)
  }
  if (!allText.includes(entry.title)) {
    errors.push(`el título del entregable publicado «${entry.title}» no aparece en la salida`)
  }
}

if (errors.length > 0) {
  console.error('verify-hub: la salida estática no es válida:')
  for (const error of errors) {
    console.error(`  - ${error}`)
  }
  process.exit(1)
}

console.log(
  `verify-hub: OK — ${textFiles.length}/${files.length} archivos de texto, ${published.length} publicados, ${hidden.length} ocultos, sin rutas privadas.`,
)
