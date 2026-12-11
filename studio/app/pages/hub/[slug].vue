<script setup lang="ts">
import { publicDeliverables } from '~/data/public-catalog'
import { publishedDeliverables } from '~/utils/catalog'

const route = useRoute()
const item = publishedDeliverables(publicDeliverables).find(
  (candidate) => candidate.slug === String(route.params.slug),
)

if (!item) {
  throw createError({ statusCode: 404, statusMessage: 'Entregable no publicado' })
}

useHead({ title: `${item.title} · CloakReel` })
</script>

<template>
  <article class="space-y-6">
    <NuxtLink to="/hub" class="text-xs text-[var(--cr-colors-accent)]">← Volver al Hub</NuxtLink>

    <header class="space-y-3">
      <p class="text-xs uppercase tracking-wide text-white/40">{{ item.kind }}</p>
      <h1 class="text-3xl font-semibold">{{ item.title }}</h1>
      <p class="max-w-2xl text-sm leading-relaxed text-white/60">{{ item.summary }}</p>
    </header>

    <div class="rounded-[var(--cr-radius-card)] border border-white/10 bg-[var(--cr-colors-surface)] p-6">
      <p class="text-sm text-white/60">
        Este entregable se publicó después de completar su checklist y ejecutar la auditoría
        previa con el escáner fail-closed.
      </p>
    </div>
  </article>
</template>
