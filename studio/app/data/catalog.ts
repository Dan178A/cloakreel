import type { Deliverable } from '../types'
import rawDeliverables from './deliverables.json'

/**
 * Catálogo de entregables del Studio.
 *
 * La fuente de verdad es `deliverables.json`: el mismo archivo lo consume el
 * Studio (con checklist y estado) y el verificador del Hub público, que
 * comprueba que nada en estado `draft` o `ready` acaba en la salida estática.
 */
export const deliverables = rawDeliverables as unknown as Deliverable[]
