import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import tailwindcss from '@tailwindcss/vite'

type CatalogEntry = { slug: string; status: string }

/**
 * Modo de construcción:
 * - `studio`: aplicación privada completa (dev y build).
 * - `hub`: export 100 % estático del Hub público; las rutas privadas de
 *   `/studio` se excluyen del bundle generado.
 */
const buildMode = process.env.CLOAK_BUILD_MODE === 'hub' ? 'hub' : 'studio'

const catalog = JSON.parse(
  readFileSync(fileURLToPath(new URL('./app/data/deliverables.json', import.meta.url)), 'utf8'),
) as CatalogEntry[]

const hubRoutes = [
  '/',
  '/hub',
  ...catalog
    .filter((entry) => entry.status === 'published')
    .map((entry) => `/hub/${entry.slug}`),
]

export default defineNuxtConfig({
  compatibilityDate: '2025-01-01',
  devtools: { enabled: false },
  modules: ['@nuxt/eslint'],
  css: ['~/assets/css/main.css'],
  typescript: {
    tsConfig: {
      compilerOptions: {
        types: ['node'],
      },
    },
  },
  vite: {
    plugins: [tailwindcss()],
  },
  app: {
    head: {
      htmlAttrs: { lang: 'es' },
      title: 'CloakReel',
      meta: [
        {
          name: 'description',
          content:
            'Studio de entregables y Hub público con auditoría fail-closed antes de publicar.',
        },
      ],
    },
  },
  runtimeConfig: {
    scannerBin: process.env.CLOAK_SCANNER_BIN ?? '',
    denylistPath: process.env.CLOAK_DENYLIST ?? '',
    exportDir: process.env.CLOAK_EXPORT_DIR ?? '.output/public',
    public: {
      buildMode,
    },
  },
  hooks: {
    'pages:extend'(pages) {
      if (buildMode !== 'hub') {
        return
      }
      // El export público nunca incluye la pantalla privada del Studio.
      const visible = pages.filter(
        (page) => page.path !== '/studio' && !page.path.startsWith('/studio/'),
      )
      pages.splice(0, pages.length, ...visible)
    },
  },
  nitro: {
    prerender: {
      crawlLinks: false,
      routes: buildMode === 'hub' ? hubRoutes : [],
    },
  },
})
