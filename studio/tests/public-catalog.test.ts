import { readFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import {
  buildPublicCatalogJson,
  DEFAULT_CATALOG_PATH,
  DEFAULT_PUBLIC_PATH,
} from '../scripts/build-public-catalog.mjs'

const catalogPath = fileURLToPath(new URL('../app/data/deliverables.json', import.meta.url))
const publicPath = fileURLToPath(new URL('../app/data/public-deliverables.json', import.meta.url))

interface CatalogEntry {
  slug: string
  title: string
  status: string
  checklist?: unknown
}

const readCatalog = async (): Promise<CatalogEntry[]> =>
  JSON.parse(await readFile(catalogPath, 'utf8')) as CatalogEntry[]

describe('catálogo público del Hub', () => {
  it('solo incluye entregables publicados', async () => {
    const catalog = await readCatalog()
    const publicCatalog = JSON.parse(
      buildPublicCatalogJson(catalog as unknown as Array<Record<string, unknown>>),
    ) as CatalogEntry[]

    expect(publicCatalog.length).toBeGreaterThan(0)
    expect(publicCatalog.every((entry) => entry.status === 'published')).toBe(true)
    expect(publicCatalog.map((entry) => entry.slug)).toEqual(
      catalog.filter((entry) => entry.status === 'published').map((entry) => entry.slug),
    )
  })

  it('no expone el checklist interno', async () => {
    const catalog = await readCatalog()
    const publicCatalog = JSON.parse(
      buildPublicCatalogJson(catalog as unknown as Array<Record<string, unknown>>),
    ) as CatalogEntry[]
    for (const entry of publicCatalog) {
      expect(entry).not.toHaveProperty('checklist')
    }
  })

  it('el archivo versionado está sincronizado con el catálogo completo', async () => {
    const catalog = await readCatalog()
    const committed = await readFile(publicPath, 'utf8')
    expect(committed).toBe(
      buildPublicCatalogJson(catalog as unknown as Array<Record<string, unknown>>),
    )
  })

  it('expone las rutas del repositorio', () => {
    expect(DEFAULT_CATALOG_PATH.replace(/\\/g, '/')).toContain('app/data/deliverables.json')
    expect(DEFAULT_PUBLIC_PATH.replace(/\\/g, '/')).toContain('app/data/public-deliverables.json')
  })
})
