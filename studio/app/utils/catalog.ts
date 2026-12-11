import type { ChecklistItem, Deliverable, DeliverableStatus } from '../types'

/** Estados disponibles, en orden de avance. */
export const STATUS_ORDER: readonly DeliverableStatus[] = ['draft', 'ready', 'published']

export const STATUS_LABELS: Record<DeliverableStatus, string> = {
  draft: 'Borrador',
  ready: 'Listo',
  published: 'Publicado',
}

export function statusLabel(status: DeliverableStatus): string {
  return STATUS_LABELS[status]
}

/** Un entregable es público únicamente si está publicado. */
export function isPublished(deliverable: { status: DeliverableStatus }): boolean {
  return deliverable.status === 'published'
}

/** Entregables que pueden aparecer en el Hub público, ordenados por título. */
export function publishedDeliverables<T extends { title: string; status: DeliverableStatus }>(
  list: readonly T[],
): T[] {
  return list
    .filter(isPublished)
    .slice()
    .sort((left, right) => left.title.localeCompare(right.title, 'es'))
}

export interface ChecklistSummary {
  done: number
  total: number
  percent: number
}

export function checklistSummary(deliverable: Deliverable): ChecklistSummary {
  const total = deliverable.checklist.length
  const done = deliverable.checklist.filter((item) => item.done).length
  const percent = total === 0 ? 0 : Math.round((done / total) * 100)
  return { done, total, percent }
}

export function pendingChecklistItems(deliverable: Deliverable): ChecklistItem[] {
  return deliverable.checklist.filter((item) => !item.done)
}

/**
 * Razones por las que la auditoría previa todavía no puede ejecutarse.
 * La lista vacía significa que el entregable está listo para auditar.
 */
export function auditBlockers(deliverable: Deliverable): string[] {
  const blockers: string[] = []
  if (deliverable.status === 'draft') {
    blockers.push('Marca el entregable como «Listo» antes de auditar.')
  }
  const pending = pendingChecklistItems(deliverable)
  for (const item of pending) {
    blockers.push(`Checklist pendiente: «${item.label}».`)
  }
  return blockers
}

export function canAudit(deliverable: Deliverable): boolean {
  return auditBlockers(deliverable).length === 0
}

/** Un `ready` con el checklist completo es el único estado publicable. */
export function canPublish(deliverable: Deliverable): boolean {
  return deliverable.status === 'ready' && canAudit(deliverable)
}

/** Siguiente estado en el flujo; `published` es terminal. */
export function nextStatus(status: DeliverableStatus): DeliverableStatus {
  switch (status) {
    case 'draft':
      return 'ready'
    case 'ready':
      return 'published'
    case 'published':
      return 'published'
  }
}

/** Texto para el botón de auditoría según el estado del entregable. */
export function auditLabel(deliverable: Deliverable): string {
  if (canAudit(deliverable)) {
    return 'Ejecutar auditoría previa'
  }
  return 'Auditoría bloqueada'
}
