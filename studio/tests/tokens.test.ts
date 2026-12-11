import { readFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import {
  DEFAULT_OUTPUT_PATH,
  DEFAULT_TOKENS_PATH,
  flattenTokens,
  formatTokenValue,
  generateTokensCss,
  toCssVariableName,
} from '../scripts/build-tokens.mjs'

const tokensPath = fileURLToPath(new URL('../../tokens/design-tokens.json', import.meta.url))
const generatedPath = fileURLToPath(new URL('../app/assets/css/tokens.css', import.meta.url))

const readTokens = async (): Promise<Record<string, unknown>> =>
  JSON.parse(await readFile(tokensPath, 'utf8')) as Record<string, unknown>

describe('aplanado de tokens', () => {
  it('aplana objetos anidados con guiones', () => {
    expect(flattenTokens({ colors: { bg: '#000', text: '#fff' } })).toEqual({
      'colors-bg': '#000',
      'colors-text': '#fff',
    })
  })

  it('conserva los valores primitivos sin transformarlos', () => {
    expect(flattenTokens({ radius: { card: '12px' }, size: 4 })).toEqual({
      'radius-card': '12px',
      size: 4,
    })
  })

  it('construye nombres de variable seguros y estables', () => {
    expect(toCssVariableName('colors-bg')).toBe('--cr-colors-bg')
    expect(toCssVariableName('Espacio Raro!')).toBe('--cr-espacio-raro')
  })

  it('entrecomilla solo los valores con espacios', () => {
    expect(formatTokenValue('#0B0F17')).toBe('#0B0F17')
    expect(formatTokenValue('12px')).toBe('12px')
    expect(formatTokenValue('Cloak Reel')).toBe('"Cloak Reel"')
    expect(formatTokenValue(4)).toBe('4')
  })
})

describe('generación de tokens.css', () => {
  it('genera variables CSS deterministas a partir del JSON', async () => {
    const tokens = await readTokens()
    const css = generateTokensCss(tokens)

    expect(css).toContain('--cr-colors-bg: #0B0F17;')
    expect(css).toContain('--cr-colors-surface: #121826;')
    expect(css).toContain('--cr-colors-accent: #22D3EE;')
    expect(css).toContain('--cr-radius-card: 12px;')
    expect(css).toContain('--cr-brand: CloakReel;')
    expect(css).toContain(':root {')
    expect(css.trimEnd().endsWith('}')).toBe(true)
    // Determinista: dos ejecuciones producen exactamente lo mismo.
    expect(generateTokensCss(tokens)).toBe(css)
  })

  it('ordena las variables alfabéticamente', async () => {
    const css = generateTokensCss(await readTokens())
    const names = [...css.matchAll(/^\s{2}(--cr-[a-z0-9-]+):/gm)].map((match) => match[1])
    expect(names.length).toBeGreaterThan(3)
    expect(names).toEqual([...names].sort())
  })

  it('el archivo versionado está sincronizado con el JSON', async () => {
    const tokens = await readTokens()
    const committed = await readFile(generatedPath, 'utf8')
    expect(committed).toBe(generateTokensCss(tokens))
  })

  it('expone las rutas por defecto del repositorio', () => {
    expect(DEFAULT_TOKENS_PATH.replace(/\\/g, '/')).toContain('tokens/design-tokens.json')
    expect(DEFAULT_OUTPUT_PATH.replace(/\\/g, '/')).toContain('app/assets/css/tokens.css')
  })
})
