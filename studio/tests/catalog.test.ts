import { describe, expect, it } from 'vitest'
import { deliverables } from '../app/data/catalog'
import type { Deliverable } from '../app/types'
import {
  auditBlockers,
  canAudit,
  canPublish,
  checklistSummary,
  isPublished,
  nextStatus,
  pendingChecklistItems,
  publishedDeliverables,
  statusLabel,
} from '../app/utils/catalog'

function build(overrides: Partial<Deliverable> = {}): Deliverable {
  return {
    slug: 'ejemplo',
    title: 'Ejemplo',
    summary: 'Resumen',
    kind: 'Documento',
    status: 'ready',
    checklist: [
      { id: 'a', label: 'Primero', done: true },
      { id: 'b', label: 'Segundo', done: true },
    ],
    ...overrides,
  }
}

describe('catálogo público', () => {
  it('solo expone entregables publicados', () => {
    const list = [
      build({ slug: 'uno', title: 'Uno', status: 'published' }),
      build({ slug: 'dos', title: 'Dos', status: 'ready' }),
      build({ slug: 'tres', title: 'Tres', status: 'draft' }),
    ]
    const published = publishedDeliverables(list)
    expect(published.map((item) => item.slug)).toEqual(['uno'])
    expect(published.every(isPublished)).toBe(true)
  })

  it('ordena por título en español', () => {
    const list = [
      build({ slug: 'z', title: 'Zeta', status: 'published' }),
      build({ slug: 'a', title: 'Ábaco', status: 'published' }),
    ]
    expect(publishedDeliverables(list).map((item) => item.title)).toEqual(['Ábaco', 'Zeta'])
  })

  it('no muta la lista original', () => {
    const list = [build({ slug: 'b', status: 'published' }), build({ slug: 'a', status: 'published' })]
    const snapshot = list.map((item) => item.slug)
    publishedDeliverables(list)
    expect(list.map((item) => item.slug)).toEqual(snapshot)
  })
})

describe('checklist y compuertas de publicación', () => {
  it('resume el progreso del checklist', () => {
    const item = build({
      checklist: [
        { id: 'a', label: 'A', done: true },
        { id: 'b', label: 'B', done: false },
        { id: 'c', label: 'C', done: false },
      ],
    })
    expect(checklistSummary(item)).toEqual({ done: 1, total: 3, percent: 33 })
    expect(pendingChecklistItems(item).map((entry) => entry.id)).toEqual(['b', 'c'])
  })

  it('trata un checklist vacío como 0 %', () => {
    expect(checklistSummary(build({ checklist: [] }))).toEqual({ done: 0, total: 0, percent: 0 })
  })

  it('bloquea la auditoría de un borrador', () => {
    const draft = build({ status: 'draft' })
    expect(canAudit(draft)).toBe(false)
    expect(auditBlockers(draft)).toContain('Marca el entregable como «Listo» antes de auditar.')
  })

  it('bloquea la auditoría si queda checklist pendiente', () => {
    const incomplete = build({
      checklist: [
        { id: 'a', label: 'A', done: true },
        { id: 'b', label: 'B', done: false },
      ],
    })
    expect(canAudit(incomplete)).toBe(false)
    expect(auditBlockers(incomplete)).toEqual(['Checklist pendiente: «B».'])
  })

  it('permite auditar un entregable listo con checklist completo', () => {
    const ready = build()
    expect(canAudit(ready)).toBe(true)
    expect(auditBlockers(ready)).toEqual([])
  })

  it('solo permite publicar desde ready y con checklist completo', () => {
    expect(canPublish(build({ status: 'ready' }))).toBe(true)
    expect(canPublish(build({ status: 'draft' }))).toBe(false)
    expect(
      canPublish(
        build({ status: 'ready', checklist: [{ id: 'x', label: 'X', done: false }] }),
      ),
    ).toBe(false)
  })

  it('avanza estados y trata published como terminal', () => {
    expect(nextStatus('draft')).toBe('ready')
    expect(nextStatus('ready')).toBe('published')
    expect(nextStatus('published')).toBe('published')
  })

  it('etiqueta estados en español', () => {
    expect(statusLabel('draft')).toBe('Borrador')
    expect(statusLabel('ready')).toBe('Listo')
    expect(statusLabel('published')).toBe('Publicado')
  })
})

describe('datos del catálogo real', () => {
  it('tiene slugs únicos y seguros para URL', () => {
    const slugs = deliverables.map((item) => item.slug)
    expect(new Set(slugs).size).toBe(slugs.length)
    for (const slug of slugs) {
      expect(slug).toMatch(/^[a-z0-9-]+$/)
    }
  })

  it('todo entregable publicado tiene el checklist completo', () => {
    for (const item of deliverables.filter(isPublished)) {
      expect(auditBlockers(item), `el publicado ${item.slug} no está listo`).toEqual([])
    }
  })

  it('incluye estados no publicados para verificar el filtrado del Hub', () => {
    const statuses = new Set(deliverables.map((item) => item.status))
    expect(statuses.has('published')).toBe(true)
    expect(statuses.has('draft') || statuses.has('ready')).toBe(true)
  })
})
