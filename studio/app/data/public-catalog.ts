import type { PublicDeliverable } from '../types'
import rawPublicDeliverables from './public-deliverables.json'

/**
 * Catálogo reducido a los entregables publicados y a sus campos públicos.
 *
 * `public-deliverables.json` se regenera con `pnpm catalog:public` a partir de
 * `deliverables.json`. Es el único catálogo que importan las páginas del Hub,
 * de modo que el bundle estático nunca incluye borradores, pendientes ni
 * checklists internos.
 */
export const publicDeliverables = rawPublicDeliverables as unknown as PublicDeliverable[]
