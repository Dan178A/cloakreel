import { spawn } from 'node:child_process'
import { existsSync } from 'node:fs'
import { relative, resolve } from 'node:path'
import { auditBlockers } from '../../app/utils/catalog'
import { deliverables } from '../../app/data/catalog'

interface ScannerFinding {
  path: string
  kind: string
  masked?: string
  line?: number
  page?: number
  offset?: number
  detail: string
}

interface ScannerReport {
  clean?: boolean
  scanned_files?: number
  findings?: ScannerFinding[]
  errors?: string[]
}

interface ScannerResult {
  code: number | null
  stdout: string
  stderr: string
}

const SCANNER_TIMEOUT_MS = 120_000

function runScanner(binary: string, args: string[]): Promise<ScannerResult> {
  return new Promise((resolvePromise, rejectPromise) => {
    const child = spawn(binary, args, { windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] })
    let stdout = ''
    let stderr = ''
    let settled = false

    const timer = setTimeout(() => {
      child.kill()
    }, SCANNER_TIMEOUT_MS)

    child.stdout?.on('data', (chunk: Buffer) => {
      stdout += chunk.toString('utf8')
    })
    child.stderr?.on('data', (chunk: Buffer) => {
      stderr += chunk.toString('utf8')
    })
    child.on('error', (error: Error) => {
      if (settled) {
        return
      }
      settled = true
      clearTimeout(timer)
      rejectPromise(error)
    })
    child.on('close', (code: number | null) => {
      if (settled) {
        return
      }
      settled = true
      clearTimeout(timer)
      resolvePromise({ code, stdout, stderr })
    })
  })
}

export default defineEventHandler(async (event) => {
  const body = await readBody<{ slug?: string }>(event)
  const slug = typeof body?.slug === 'string' ? body.slug : ''
  const item = deliverables.find((candidate) => candidate.slug === slug)
  if (!item) {
    throw createError({ statusCode: 404, statusMessage: 'Entregable no encontrado' })
  }

  const blockers = auditBlockers(item)
  if (blockers.length > 0) {
    throw createError({ statusCode: 409, statusMessage: blockers.join(' ') })
  }

  const config = useRuntimeConfig(event)
  const scannerBin = String(config.scannerBin || '')
  const denylistPath = String(config.denylistPath || '')
  if (!scannerBin || !denylistPath) {
    throw createError({
      statusCode: 503,
      statusMessage:
        'Falta configuración del Studio: define CLOAK_SCANNER_BIN y CLOAK_DENYLIST en el entorno.',
    })
  }

  const exportDir = resolve(process.cwd(), String(config.exportDir || '.output/public'))
  const candidateTarget = resolve(exportDir, item.slug)
  const target = existsSync(candidateTarget) ? candidateTarget : exportDir
  if (!existsSync(target)) {
    throw createError({
      statusCode: 503,
      statusMessage: 'No existe el export que se quiere auditar. Ejecuta antes `pnpm generate`.',
    })
  }

  let result: ScannerResult
  try {
    result = await runScanner(scannerBin, [
      '--denylist',
      denylistPath,
      '--target',
      target,
      '--json',
    ])
  } catch {
    throw createError({
      statusCode: 502,
      statusMessage: 'No se pudo ejecutar el escáner configurado en CLOAK_SCANNER_BIN.',
    })
  }

  let report: ScannerReport | null = null
  if (result.stdout.trim()) {
    try {
      report = JSON.parse(result.stdout) as ScannerReport
    } catch {
      report = null
    }
  }

  if (!report) {
    throw createError({
      statusCode: 502,
      statusMessage:
        result.stderr.trim() || 'El escáner no devolvió un informe JSON utilizable.',
    })
  }

  return {
    ok: result.code === 0 && report.clean === true,
    code: result.code,
    target: relative(exportDir, target) || '.',
    scannedFiles: report.scanned_files ?? 0,
    findings: report.findings ?? [],
    errors: report.errors ?? [],
  }
})
