<script setup lang="ts">
const config = useRuntimeConfig()
const showStudio = computed(() => config.public.buildMode !== 'hub')
</script>

<template>
  <div class="flex min-h-screen flex-col bg-[var(--cr-colors-bg)] text-[var(--cr-colors-text)]">
    <header class="border-b border-white/10">
      <div class="mx-auto flex w-full max-w-6xl flex-wrap items-center justify-between gap-4 px-6 py-5">
        <NuxtLink to="/" class="flex items-center gap-2 text-sm font-semibold tracking-wide">
          <span class="h-2.5 w-2.5 rounded-full bg-[var(--cr-colors-accent)]" />
          CloakReel
        </NuxtLink>
        <nav class="flex items-center gap-5 text-sm text-white/60">
          <NuxtLink to="/" class="transition hover:text-white">Inicio</NuxtLink>
          <NuxtLink to="/hub" class="transition hover:text-white">Hub público</NuxtLink>
          <NuxtLink v-if="showStudio" to="/studio" class="transition hover:text-white">Studio</NuxtLink>
        </nav>
      </div>
    </header>

    <main class="mx-auto w-full max-w-6xl flex-1 px-6 py-10">
      <NuxtPage />
    </main>

    <footer class="border-t border-white/10">
      <div class="mx-auto w-full max-w-6xl px-6 py-6 text-xs text-white/40">
        CloakReel — auditoría fail-closed antes de publicar. Hub 100 % estático.
      </div>
    </footer>
  </div>
</template>
