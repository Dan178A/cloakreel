<p align="center">
  <img src="./assets/banner.svg" alt="CloakReel Banner" width="100%" />
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-cloak--scan_CLI-EF4444?style=flat-square&logo=rust&logoColor=0A0907" alt="Rust" />
  <img src="https://img.shields.io/badge/Nuxt-4_Static_Hub-1A0E0E?style=flat-square&logo=nuxtdotjs&logoColor=EF4444" alt="Nuxt 4" />
  <img src="https://img.shields.io/badge/Tokens-Design_System-1A0E0E?style=flat-square&logo=json&logoColor=EF4444" alt="Tokens" />
  <img src="https://github.com/Dan178A/cloakreel/actions/workflows/ci.yml/badge.svg" alt="CI" />
</p>

---

### El problema

Consultores, agencias y equipos de producto publican demos, videos, PDFs o repositorios y corren
el riesgo de filtrar accidentalmente nombres de clientes bajo NDA, rutas locales, correos internos
o coordenadas GPS ocultas en metadatos multimedia.

### Qué resuelve CloakReel

**CloakReel** combina un **escáner CLI en Rust (`cloak-scan`)** en modo *fail-closed* con un
**Studio privado** y un **Hub público estático** en Nuxt 4, alimentados por un único
`tokens/design-tokens.json`. El escáner audita texto, metadatos EXIF y etiquetas de video antes de
cualquier publicación, y el export estático se genera sin borradores ni rutas privadas.

---

## Arquitectura

```mermaid
flowchart LR
  TOK[tokens/design-tokens.json] --> GEN[Script de tokens]
  GEN --> CSS[app/assets/css/tokens.css]
  CSS --> ST[Studio privado]
  ST -->|nuxt generate| HUB[Hub público estático]
  HUB --> SCAN[[cloak-scan CLI - Rust]]
  DL[denylist local] --> SCAN
  MEDIA[Imágenes EXIF + Videos ffprobe] --> SCAN
  SCAN -->|0 OK / 1 Bloqueado / 2 Error| CI[CI o publicación]
```

### Capacidades implementadas

**Escáner `cloak-scan`**

- Recorrido recursivo de directorios respetando `.gitignore`, `.ignore` y `.git/info/exclude`
  sin exigir que el objetivo sea un repositorio git; se omiten archivos ocultos y `.git`.
- Búsqueda de términos con `aho-corasick`, insensible a mayúsculas y minúsculas (incluido Unicode),
  con línea real para texto y página aproximada en PDF.
- Todos los archivos se auditan como texto (UTF-8 con reemplazo de bytes inválidos), de modo que
  también se detectan cadenas incrustadas en archivos binarios.
- Auditoría EXIF en contenedores JPEG, PNG, TIFF y WebP: GPS, cámara (`Make`/`Model`), autor,
  copyright, software, serie y comentarios. Cualquier valor de metadato se compara con la denylist.
- Auditoría de video `.mp4`, `.mov` y `.m4v` mediante `ffprobe -show_format -show_streams`:
  etiquetas de formato y de cada flujo, incluidas claves de ubicación, autoría o serie.
- `--strip-exif` elimina los segmentos APP1 de EXIF/XMP en JPEG y el chunk `eXIf` (más el XMP de
  texto) en PNG, escribiendo de forma atómica y solo si hay algo que eliminar.
- Enmascaramiento (`C***l`) en toda la salida, incluido el JSON, y también de las rutas que
  aparecen en el informe.
- Códigos de salida: `0` limpio, `1` hallazgos, `2` error (fail-closed).

**Studio privado (`/studio`)**

- Catálogo de entregables con estado `draft | ready | published` y checklist por entregable.
- Progreso del checklist, motivos de bloqueo y botón de **auditoría previa** que ejecuta
  `cloak-scan --json` sobre el export y muestra los hallazgos ya enmascarados.
- El estado de los checkboxes vive en la memoria del navegador: no hay base de datos ni
  persistencia.

**Hub público**

- `pnpm generate` exporta un sitio 100 % estático (`nuxt generate`, `CLOAK_BUILD_MODE=hub`).
- Solo entran los entregables publicados, y solo con sus campos públicos (incluido `status: "published"`):
  `public-deliverables.json` no contiene checklist, borradores ni datos de gestión.
- La ruta privada `/studio` queda fuera del export; `pnpm verify:hub` comprueba que ni títulos ni
  slugs de borradores aparezcan en HTML, JS, CSS o payloads generados.

**Tokens**

- `tokens/design-tokens.json` es la única fuente de verdad; `pnpm tokens` genera
  `app/assets/css/tokens.css` con variables `--cr-*`.
- Un test falla si el CSS versionado deja de coincidir con el JSON.

---

## Requisitos

- Rust estable (edición 2021) con `rustfmt` y `clippy`.
- Node 24 y pnpm 9.
- `ffmpeg`/`ffprobe` en `PATH` para analizar video (en CI se instalan; la prueba de video se omite
  localmente si no están, salvo que `CLOAK_SCAN_REQUIRE_TOOLS=1` la haga obligatoria).

## Inicio rápido

```bash
# Escáner: tests, formato y lint
cd scanner
cargo test
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings

# Auditar un directorio (fail-closed: sin denylist válida no hay resultado "limpio")
cargo run -- --denylist ../denylist.example.txt --target ../studio

# Auditoría en JSON (los términos nunca viajan en claro)
cargo run -- --denylist ../denylist.example.txt --target ../studio --json

# Limpiar metadatos EXIF/XMP de una imagen (JPEG o PNG)
cargo run -- --denylist ../denylist.example.txt --target ../ruta/foto.jpg --strip-exif

# Studio y Hub
cd ../studio
pnpm install
pnpm dev          # Studio privado con servidor local
pnpm lint
pnpm typecheck
pnpm test
pnpm generate     # Hub público estático en .output/public
pnpm verify:hub   # Verifica que no se filtraron borradores ni rutas privadas
pnpm tokens       # Regenera app/assets/css/tokens.css desde el JSON
```

## Uso del escáner

```text
cloak-scan --denylist <ARCHIVO> --target <RUTA> [--json] [--strip-exif]
```

| Opción | Descripción |
| --- | --- |
| `--denylist <ARCHIVO>` | Obligatoria. Un término por línea; las líneas vacías y las que empiezan por `#` se ignoran. Si no existe o no tiene términos, el escáner falla con exit code 2. |
| `--target <RUTA>` | Directorio o archivo a auditar. |
| `--json` | Informe JSON legible por máquinas. Los hallazgos van enmascarados. |
| `--strip-exif` | Elimina metadatos EXIF/XMP del archivo indicado en `--target` (JPEG o PNG). |

| Código | Significado |
| --- | --- |
| `0` | Sin hallazgos y sin errores. |
| `1` | Hallazgos: la publicación debe bloquearse. |
| `2` | Error: denylist ausente/vacía, objetivo inexistente, archivo ilegible, contenedor EXIF dañado, `ffprobe` ausente o fallo interno. |

Informe JSON de ejemplo:

```json
{
  "target": "../studio",
  "scanned_files": 25,
  "skipped_files": 0,
  "denylist_entries": 3,
  "clean": false,
  "findings": [
    {
      "path": "notas/entrega.md",
      "kind": "text",
      "masked": "C***l",
      "line": 2,
      "detail": "coincidencia en texto"
    }
  ],
  "errors": []
}
```

`clean` solo es `true` cuando no hay hallazgos **ni** errores.

### Configuración por entorno

| Variable | Uso |
| --- | --- |
| `CLOAK_FFPROBE` | Nombre o ruta del binario `ffprobe` (por defecto `ffprobe` en `PATH`). |
| `CLOAK_SCANNER_BIN` | Ruta del binario que ejecuta el botón de auditoría del Studio. |
| `CLOAK_DENYLIST` | Denylist que usa el Studio para la auditoría previa. |
| `CLOAK_EXPORT_DIR` | Directorio del export que audita el Studio (por defecto `.output/public`). |
| `CLOAK_BUILD_MODE` | `hub` genera únicamente el Hub público; cualquier otro valor levanta el Studio completo. |

En el Studio, copia `studio/.env.example` como `studio/.env`. No hay credenciales en el repositorio.

---

## Estructura del proyecto

```text
cloakreel/
├─ scanner/                 # CLI cloak-scan en Rust (fuente, tests unitarios y de integración)
├─ studio/                  # Studio privado + Hub estático (Nuxt 4, Vue 3, TS, Tailwind v4)
│  ├─ app/                  # páginas, catálogo, utilidades y estilos (tokens.css generado)
│  ├─ scripts/              # tokens -> CSS, catálogo público y verificación del Hub
│  ├─ server/api/audit.post.ts  # auditoría previa contra el export
│  └─ tests/                # vitest de la lógica del Studio y de los scripts
├─ tokens/design-tokens.json
├─ assets/banner.svg
├─ denylist.example.txt
└─ .github/workflows/ci.yml
```

## CI

`.github/workflows/ci.yml` se ejecuta en `push` y `pull_request` sobre `main`:

- **Escáner:** `cargo fmt --check`, `cargo clippy -D warnings` y `cargo test` con `ffmpeg`
  instalado y `CLOAK_SCAN_REQUIRE_TOOLS=1` (la prueba de video real no se puede omitir).
- **Studio y Hub:** instalación con `--frozen-lockfile`, `lint`, `typecheck`, `test`,
  `pnpm generate`, `pnpm verify:hub` y la compuerta `cloak-scan` sobre `.output/public` con una
  denylist derivada de `denylist.example.txt`. La compuerta debe fallar (exit 1) ante una fuga
  plantada y ante una denylist vacía (exit 2).

## Límites conocidos

- El stripping de metadatos solo admite JPEG y PNG; en TIFF/WebP el EXIF se detecta pero
  `--strip-exif` termina con exit 2.
- En PDF la página es aproximada: se cuentan objetos `/Type /Page` anteriores a la coincidencia.
- Los archivos y directorios ocultos (incluido `.git`) no se auditan.
- No se auditan nombres de archivo, solo contenido y metadatos.
- El estado de los checklists del Studio no se persiste: es una vista de trabajo en el navegador.
- El botón de auditoría requiere el Studio con servidor (`pnpm dev` o `pnpm build`); el Hub
  estático no incluye la ruta `/api/audit`.
