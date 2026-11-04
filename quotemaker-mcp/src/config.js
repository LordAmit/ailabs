// Loads config.toml and resolves its paths against the directory that holds it.
import { readFileSync } from 'node:fs'
import { dirname, isAbsolute, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parse } from 'smol-toml'

export const SERVER_DIR = resolve(dirname(fileURLToPath(import.meta.url)), '..')

const DEFAULTS = {
  app_dir: '../quotemaker',
  quotes_dir: 'quotes',
  app_url: '',
  idle_timeout_seconds: 120,
}

function resolvePath(baseDir, value) {
  return isAbsolute(value) ? value : resolve(baseDir, value)
}

function idleTimeout(value) {
  if (typeof value !== 'number' || !Number.isInteger(value) || value < 0) {
    throw new Error(`idle_timeout_seconds must be a non-negative integer, got ${JSON.stringify(value)}`)
  }
  return value
}

// Returns { appDir, quotesDir, appUrl, idleTimeoutSeconds }. appDir and
// quotesDir are absolute. appUrl is a non-empty string or null.
// idleTimeoutSeconds is a non-negative integer; 0 disables the idle shutdown.
// A missing file yields the defaults; a malformed file or value throws.
export function loadConfig(configPath = resolve(SERVER_DIR, 'config.toml')) {
  let fromFile = {}
  try {
    fromFile = parse(readFileSync(configPath, 'utf8'))
  } catch (err) {
    if (err.code !== 'ENOENT') throw err
  }
  const baseDir = dirname(configPath)
  const merged = { ...DEFAULTS, ...fromFile }
  const appUrl = typeof merged.app_url === 'string' ? merged.app_url.trim() : ''
  return {
    appDir: resolvePath(baseDir, String(merged.app_dir)),
    quotesDir: resolvePath(baseDir, String(merged.quotes_dir)),
    appUrl: appUrl || null,
    idleTimeoutSeconds: idleTimeout(merged.idle_timeout_seconds),
  }
}
