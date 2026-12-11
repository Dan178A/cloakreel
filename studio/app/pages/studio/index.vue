<script setup lang="ts">
import { deliverables } from '~/data/catalog'
import type { Deliverable, DeliverableStatus } from '~/types'
import {
  auditBlockers,
  auditLabel,
  canAudit,
  checklistSummary,
  statusLabel,
} from '~/utils/catalog'

interface AuditFinding {
  path: string
  kind: string
  masked?: string
  line?: number
  page?: number
  offset?: number
  detail: string
}

interface AuditResponse {
  ok: boolean
  code: number | null
  target: string
  scannedFiles: number
  findings: AuditFinding[]
  errors: string[]
}

interface AuditState {
  loading: boolean
  message: string
  clean: boolean | null
  findings: AuditFinding[]
  errors: string[]
}

const items = ref<Deliverable[]>(
  deliverables.map((item) => ({
    ...item,
    checklist: item.checklist.map((entry) => ({ ...entry })),
  })),
)

const audits = reactive<Record<string, AuditState>>({})

function stateFor(slug: string): AuditState {
  let state = audits[slug]
  if (!state) {
    state = { loading: false, message: '', clean: null, findings: [], errors: [] }
    audits[slug] = state
  }
  return state
}

function badgeClass(status: DeliverableStatus): string {
  switch (status) {
    case 'published':
      return 'bg-emerald-500/15 text-emerald-300'
    case 'ready':
      return 'bg-cyan-500/15 text-cyan-300'
    case 'draft':
      return 'bg-white/10 text-white/60'
  }
}

function toggle(item: Deliverable, id: string): void {
  const entry = item.checklist.find((candidate) => candidate.id === id)
  if (entry) {
    entry.done = !entry.done
  }
}

async function runAudit(item: Deliverable): Promise<void> {
  const state = stateFor(item.slug)
  if (!canAudit(item)) {
    state.message = auditBlockers(item).join(' ')
    return
  }

  state.loading = true
  state.message = ''
  state.clean = null
  state.findings = []
  state.errors = []

  try {
    const response = await $fetch<AuditResponse>('/api/audit', {
      method: 'POST',
      body: { slug: item.slug },
    })
    state.clean = response.ok
    state.findings = response.findings
    state.errors = response.errors
    state.message = response.ok
      ? `Auditoría limpia en ${response.target} (${response.scannedFiles} archivo(s)).`
      : 'Auditoría bloqueada: revisa los hallazgos antes de publicar.'
  } catch (error) {
    const failure = error as { data?: { statusMessage?: string }, message?: string }
    state.message = failure.data?.statusMessage ?? failure.message ?? 'No se pudo ejecutar la auditoría.'
  } finally {
    state.loading = false
  }
}
</script>

<template>
  <section class="space-y-8">
    <header class="space-y-3">
      <p class="text-xs font-semibold uppercase tracking-[0.3em] text-[var(--cr-colors-accent)]">
        Studio privado
      </p>
      <h1 class="text-3xl font-semibold">Entregables y auditoría previa</h1>
      <p class="max-w-2xl text-sm leading-relaxed text-white/60">
        Completa el checklist de cada entregable y ejecuta el escáner sobre el export antes de
        publicar. El Hub público solo muestra lo que esté en estado «Publicado».
      </p>
    </header>

    <div class="grid gap-6 lg:grid-cols-2">
      <article
        v-for="item in items"
        :key="item.slug"
        class="flex flex-col rounded-[var(--cr-radius-card)] border border-white/10 bg-[var(--cr-colors-surface)] p-6"
      >
        <div class="flex items-start justify-between gap-3">
          <div>
            <h2 class="text-lg font-semibold">{{ item.title }}</h2>
            <p class="text-xs uppercase tracking-wide text-white/40">{{ item.kind }}</p>
          </div>
          <span class="rounded-full px-3 py-1 text-xs font-semibold" :class="badgeClass(item.status)">
            {{ statusLabel(item.status) }}
          </span>
        </div>

        <p class="mt-3 text-sm leading-relaxed text-white/60">{{ item.summary }}</p>

        <div class="mt-4">
          <div class="flex items-center justify-between text-xs text-white/50">
            <span>Checklist</span>
            <span>{{ checklistSummary(item).done }}/{{ checklistSummary(item).total }}</span>
          </div>
          <div class="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-white/10">
            <div
              class="h-full rounded-full bg-[var(--cr-colors-accent)] transition-all"
              :style="{ width: `${checklistSummary(item).percent}%` }"
            />
          </div>
        </div>

        <ul class="mt-4 space-y-2">
          <li v-for="entry in item.checklist" :key="entry.id">
            <label class="flex cursor-pointer items-start gap-2 text-sm text-white/70">
              <input
                type="checkbox"
                class="mt-0.5 accent-[var(--cr-colors-accent)]"
                :checked="entry.done"
                @change="toggle(item, entry.id)"
              >
              <span :class="{ 'line-through opacity-50': entry.done }">{{ entry.label }}</span>
            </label>
          </li>
        </ul>

        <div class="mt-5 space-y-2">
          <button
            type="button"
            class="w-full rounded-full px-4 py-2 text-sm font-semibold transition disabled:cursor-not-allowed disabled:opacity-40"
            :class="
              stateFor(item.slug).clean === false
                ? 'bg-amber-400/90 text-black'
                : 'bg-[var(--cr-colors-accent)] text-black hover:opacity-90'
            "
            :disabled="stateFor(item.slug).loading || !canAudit(item)"
            @click="runAudit(item)"
          >
            {{ stateFor(item.slug).loading ? 'Auditando…' : auditLabel(item) }}
          </button>

          <p v-if="!canAudit(item)" class="text-xs text-amber-300/80">
            {{ auditBlockers(item).join(' ') }}
          </p>

          <div
            v-if="stateFor(item.slug).message"
            class="rounded-md border border-white/10 bg-black/20 p-3 text-xs"
          >
            <p :class="stateFor(item.slug).clean ? 'text-emerald-300' : 'text-amber-300'">
              {{ stateFor(item.slug).message }}
            </p>
            <ul v-if="stateFor(item.slug).findings.length" class="mt-2 space-y-1 text-white/70">
              <li
                v-for="(finding, index) in stateFor(item.slug).findings"
                :key="`${finding.path}-${index}`"
              >
                [{{ finding.kind }}] {{ finding.path }}<span v-if="finding.line"> · línea {{ finding.line }}</span><span v-if="finding.page"> · página {{ finding.page }}</span><span v-if="finding.masked"> · {{ finding.masked }}</span>
                <span class="text-white/40"> — {{ finding.detail }}</span>
              </li>
            </ul>
            <ul v-if="stateFor(item.slug).errors.length" class="mt-2 space-y-1 text-red-300">
              <li v-for="(error, index) in stateFor(item.slug).errors" :key="`${index}-${error}`">
                {{ error }}
              </li>
            </ul>
          </div>
        </div>
      </article>
    </div>

    <p class="rounded-[var(--cr-radius-card)] border border-white/10 bg-black/20 p-4 text-xs leading-relaxed text-white/40">
      La auditoría ejecuta <code>cloak-scan --json</code> sobre el export y solo está disponible en el
      Studio con servidor. El Hub generado es estático: no incluye esta ruta, ni secretos, ni
      llamadas a base de datos.
    </p>
  </section>
</template>
