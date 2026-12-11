export function flattenTokens(
  node: Record<string, unknown>,
  prefix?: string[],
  target?: Record<string, string | number>,
): Record<string, string | number>

export function toCssVariableName(key: string): string

export function formatTokenValue(value: string | number): string

export function generateTokensCss(tokens: Record<string, unknown>): string

export const DEFAULT_TOKENS_PATH: string
export const DEFAULT_OUTPUT_PATH: string
