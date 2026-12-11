<script setup lang="ts">
import { publicDeliverables } from '~/data/public-catalog'
import { publishedDeliverables } from '~/utils/catalog'

const items = publishedDeliverables(publicDeliverables)
</script>

<template>
  <section class="space-y-8">
    <header class="space-y-3">
      <p class="text-xs font-semibold uppercase tracking-[0.3em] text-[var(--cr-colors-accent)]">
        Hub público
      </p>
      <h1 class="text-3xl font-semibold">Entregables publicados</h1>
      <p class="max-w-2xl text-sm leading-relaxed text-white/60">
        Esta página se genera de forma estática. Solo aparecen los entregables en estado
        «Publicado»; los borradores y los pendientes de auditoría quedan fuera del export.
      </p>
    </header>

    <div class="grid gap-6 md:grid-cols-2">
      <NuxtLink
        v-for="item in items"
        :key="item.slug"
        :to="`/hub/${item.slug}`"
        class="group rounded-[var(--cr-radius-card)] border border-white/10 bg-[var(--cr-colors-surface)] p-6 transition hover:border-[var(--cr-colors-accent)]/60"
      >
        <p class="text-xs uppercase tracking-wide text-white/40">{{ item.kind }}</p>
        <h2 class="mt-2 text-lg font-semibold group-hover:text-[var(--cr-colors-accent)]">
          {{ item.title }}
        </h2>
        <p class="mt-2 text-sm leading-relaxed text-white/60">{{ item.summary }}</p>
        <span class="mt-4 inline-block text-xs text-[var(--cr-colors-accent)]">Ver detalle →</span>
      </NuxtLink>
    </div>

    <p v-if="items.length === 0" class="text-sm text-white/50">
      Todavía no hay entregables publicados.
    </p>
  </section>
</template>
