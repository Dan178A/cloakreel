#!/usr/bin/env node
/**
 * Compila `tokens/design-tokens.json` a variables CSS.
 *
 * El JSON es la única fuente de verdad: este script no añade valores propios,
 * solo aplana las claves y les antepone el prefijo `--cr-`.
 *
 * Uso: `pnpm tokens`
 */
import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))

export const DEFAULT_TOKENS_PATH = resolve(here, '../../tokens/design-tokens.json')
export const DEFAULT_OUTPUT_PATH = resolve(here, '../app/assets/css/tokens.css')

/**
 * Aplana un objeto anidado: `{ colors: { bg: '#000' } }` -> `{ 'colors-bg': '#000' }`.
 * @param {Record<string, unknown>} node
 * @param {string[]} prefix
 * @param {Record<string, string | number>} target
 * @returns {Record<string, string | number>}
 */
export function flattenTokens(node, prefix = [], target = {}) {
  for (const [key, value] of Object.entries(node)) {
    if (value !== null && typeof value === 'object' && !Array.isArray(value)) {
      flattenTokens(/** @type {Record<string, unknown>} */ (value), [...prefix, key], target)
      continue
    }
    target[[...prefix, key].join('-')] = /** @type {string | number} */ (value)
  }
  return target
}

/**
 * Convierte una clave aplanada en una custom property CSS.
 * @param {string} key
 * @returns {string}
 */
export function toCssVariableName(key) {
  const normalized = key
    .replace(/[^a-zA-Z0-9-]+/g, '-')
    .replace(/-{2,}/g, '-')
    .replace(/^-|-$/g, '')
    .toLowerCase()
  return `--cr-${normalized}`
}

/**
 * Serializa un valor para CSS: los números van tal cual y los textos solo se
 * entrecomillan cuando contienen espacios (colores y medidas quedan intactos).
 * @param {string | number} value
 * @returns {string}
 */
export function formatTokenValue(value) {
  if (typeof value === 'number') {
    return Number.isFinite(value) ? String(value) : '0'
  }
  const text = String(value)
  if (/\s/.test(text)) {
    return `"${text.replace(/\\/g, '\\\\').replace(/"/g, '\\"')}"`
  }
  return text
}

/**
 * Genera el CSS completo a partir del objeto de tokens.
 * @param {Record<string, unknown>} tokens
 * @returns {string}
 */
export function generateTokensCss(tokens) {
  const flat = flattenTokens(tokens)
  const declarations = Object.keys(flat)
    .sort()
    .map((key) => `  ${toCssVariableName(key)}: ${formatTokenValue(flat[key])};`)
  return [
    '/* Archivo generado desde tokens/design-tokens.json. No editar a mano. */',
    '/* Regenera con: pnpm tokens */',
    ':root {',
    ...declarations,
    '}',
    '',
  ].join('\n')
}

async function main() {
  const tokensPath = process.argv[2] ? resolve(process.argv[2]) : DEFAULT_TOKENS_PATH
  const outputPath = process.argv[3] ? resolve(process.argv[3]) : DEFAULT_OUTPUT_PATH

  const raw = await readFile(tokensPath, 'utf8')
  const tokens = JSON.parse(raw)
  const css = generateTokensCss(tokens)

  await mkdir(dirname(outputPath), { recursive: true })
  await writeFile(outputPath, css, 'utf8')
  process.stdout.write(`tokens: ${Object.keys(flattenTokens(tokens)).length} variables -> ${outputPath}\n`)
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  await main()
}
