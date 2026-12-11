<script setup lang="ts">
import { publicDeliverables } from '~/data/public-catalog'

const config = useRuntimeConfig()
const isHub = computed(() => config.public.buildMode === 'hub')
const publishedCount = computed(() => publicDeliverables.length)
</script>

<template>
  <section class="space-y-10">
    <div class="space-y-4">
      <p class="text-xs font-semibold uppercase tracking-[0.3em] text-[var(--cr-colors-accent)]">
        Entregables sin fugas
      </p>
      <h1 class="max-w-3xl text-4xl font-semibold leading-tight">
        Publica demos y documentos con una auditoría previa que no perdona omisiones.
      </h1>
      <p class="max-w-2xl text-sm leading-relaxed text-white/60">
        CloakReel combina un escáner fail-closed en Rust con un Studio privado y un Hub
        público estático. Si la denylist falta o está vacía, nada se declara limpio.
      </p>
    </div>

    <div class="grid gap-4 sm:grid-cols-3">
      <div class="rounded-[var(--cr-radius-card)] border border-white/10 bg-[var(--cr-colors-surface)] p-5">
        <p class="text-sm font-semibold">Texto</p>
        <p class="mt-1 text-xs text-white/50">Términos prohibidos con línea real y salida enmascarada.</p>
      </div>
      <div class="rounded-[var(--cr-radius-card)] border border-white/10 bg-[var(--cr-colors-surface)] p-5">
        <p class="text-sm font-semibold">EXIF</p>
        <p class="mt-1 text-xs text-white/50">GPS, cámara y autor detectados; limpieza integrada.</p>
      </div>
      <div class="rounded-[var(--cr-radius-card)] border border-white/10 bg-[var(--cr-colors-surface)] p-5">
        <p class="text-sm font-semibold">Video</p>
        <p class="mt-1 text-xs text-white/50">Etiquetas de formato y flujo auditadas con ffprobe.</p>
      </div>
    </div>

    <div class="flex flex-wrap items-center gap-3">
      <NuxtLink
        to="/hub"
        class="rounded-full bg-[var(--cr-colors-accent)] px-5 py-2.5 text-sm font-semibold text-black transition hover:opacity-90"
      >
        Ver el Hub público
      </NuxtLink>
      <NuxtLink
        v-if="!isHub"
        to="/studio"
        class="rounded-full border border-white/15 px-5 py-2.5 text-sm font-semibold text-white/80 transition hover:border-white/40 hover:text-white"
      >
        Abrir el Studio
      </NuxtLink>
      <span class="text-xs text-white/40">{{ publishedCount }} entregable(s) publicado(s)</span>
    </div>
  </section>
</template>
