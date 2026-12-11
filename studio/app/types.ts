export type DeliverableStatus = 'draft' | 'ready' | 'published'

export interface ChecklistItem {
  id: string
  label: string
  done: boolean
}

export interface Deliverable {
  slug: string
  title: string
  summary: string
  kind: string
  status: DeliverableStatus
  checklist: ChecklistItem[]
}

/** Campos públicos que sí viajan al bundle estático del Hub. */
export type PublicDeliverable = Pick<
  Deliverable,
  'slug' | 'title' | 'summary' | 'kind' | 'status'
>
