<p align="center">
  <img src="./assets/banner.svg" alt="CloakReel Banner" width="100%" />
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-cloak--scan_CLI-EF4444?style=flat-square&logo=rust&logoColor=0A0907" alt="Rust" />
  <img src="https://img.shields.io/badge/Nuxt-4_Static_Hub-1A0E0E?style=flat-square&logo=nuxtdotjs&logoColor=EF4444" alt="Nuxt 4" />
  <img src="https://img.shields.io/badge/Tokens-Design_System-1A0E0E?style=flat-square&logo=json&logoColor=EF4444" alt="Tokens" />
</p>

---

### El problema
Consultores, agencias y equipos de producto publican demos, videos, PDFs o repositorios y corren el riesgo de filtrar accidentalmente nombres de clientes bajo NDA, rutas locales, correos internos o coordenadas GPS ocultas en metadatos multimedia.

### Qué resuelve CloakReel
**CloakReel** combina un **Studio de entregables y Hub público estático en Nuxt 4** (alimentado por un único `design-tokens.json`) con un **escáner CLI en Rust (`cloak-scan`)** en modo *fail-closed* que audita texto, metadatos EXIF y tags de video antes de cualquier publicación.

---

## Arquitectura

```mermaid
flowchart LR
  TOK[design-tokens.json] --> ST[Studio Nuxt 4]
  ST -->|nuxt generate| HUB[Hub Público Estático]
  DL[denylist.txt local] --> SCAN[[cloak-scan CLI - Rust]]
  HUB --> SCAN
  MEDIA[Imágenes EXIF + Videos ffprobe] --> SCAN
  SCAN -->|Exit 0 OK / Exit 1 Bloqueado| CI[CI/CD o Publicación]
```

### Capacidades clave
- **Modo *fail-closed*:** Si la *denylist* no existe o está vacía, el escáner falla explícitamente (nunca reporta "limpio" por omisión).
- **Logs enmascarados:** Reporta coincidencias como `A***p` para no replicar el término sensible en la salida de CI.
- **Hub 100% estático:** Exportación limpia sin backend ni secretos expuestos.

---

## Estructura del proyecto

```text
cloakreel/
├─ scanner/              # CLI cloak-scan en Rust (fail-closed + tests)
├─ studio/               # Studio + Hub estático en Nuxt 4
├─ tokens/               # Fuente única de tokens de marca
├─ assets/               # Identidad visual
└─ denylist.example.txt  # Plantilla local de términos prohibidos
```

## Inicio rápido

```bash
# 1. Ejecutar tests del escáner Rust
cd scanner && cargo test

# 2. Correr escáner
cargo run

# 3. Iniciar Studio Nuxt 4
cd ../studio && pnpm install && pnpm dev
```
