import { execFileSync, spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import { once } from 'node:events'
import { mkdtemp, readdir, readFile, rm } from 'node:fs/promises'
import { createServer } from 'node:http'
import { extname, join, resolve, sep } from 'node:path'
import { pathToFileURL } from 'node:url'

const { EDGE, connect, freePort, sleep } = await import(
  pathToFileURL(process.env.NODEKEEP_CDP_HELPER)
)
export { sleep }
export function checkWindow() {
  execFileSync('sh', [process.env.NODEKEEP_WINDOW_CHECK], { stdio: 'inherit' })
}

export const evaluate = (page, fn, ...args) => page.evaluate(`(${fn})(...${JSON.stringify(args)})`)

export async function launch(name, savedProfile) {
  checkWindow()
  const profile =
    savedProfile ?? (await mkdtemp(join(process.env.NODEKEEP_EVIDENCE, `profile-${name}-`)))
  const port = await freePort()
  const proc = spawn(
    EDGE,
    [
      '--headless=new',
      '--no-first-run',
      '--no-default-browser-check',
      '--disable-background-networking',
      '--disable-extensions',
      '--disable-component-update',
      '--no-proxy-server',
      '--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE localhost, EXCLUDE 127.0.0.1',
      `--user-data-dir=${profile}`,
      `--remote-debugging-port=${port}`,
      'about:blank',
    ],
    { stdio: 'ignore' },
  )
  const exited = once(proc, 'exit')
  const terminate = () => proc.kill('SIGKILL')
  process.once('exit', terminate)
  try {
    for (let attempt = 0; attempt < 100; attempt++) {
      try {
        const version = await fetch(`http://127.0.0.1:${port}/json/version`).then((response) =>
          response.json(),
        )
        const browser = await connect(port)
        return {
          browser,
          version: version.Browser,
          async close() {
            await Promise.race([browser.send('Browser.close').catch(() => {}), sleep(1500)])
            browser.socket.close()
            if (proc.exitCode === null) terminate()
            await exited
            process.removeListener('exit', terminate)
            if (!savedProfile) await rm(profile, { recursive: true, force: true })
          },
        }
      } catch {
        await sleep(100)
      }
    }
    throw new Error('Isolated Edge did not start')
  } catch (error) {
    terminate()
    await exited
    throw error
  }
}

const types = new Map(
  Object.entries({
    '.html': 'text/html',
    '.js': 'text/javascript',
    '.css': 'text/css',
    '.wasm': 'application/wasm',
    '.webmanifest': 'application/manifest+json',
    '.ico': 'image/x-icon',
    '.svg': 'image/svg+xml',
    '.png': 'image/png',
    '.webp': 'image/webp',
    '.jpg': 'image/jpeg',
    '.woff2': 'font/woff2',
    '.woff': 'font/woff',
    '.json': 'application/json',
  }),
)

export async function serveFile(root, path, response, mime) {
  const file = resolve(root, path || 'index.html')
  if (file.startsWith(resolve(root) + sep)) {
    try {
      const bytes = await readFile(file)
      response.writeHead(200, {
        'content-type': mime ?? types.get(extname(file)) ?? 'application/octet-stream',
        'cache-control': 'no-store',
      })
      return response.end(bytes)
    } catch (error) {
      if (error.code !== 'ENOENT') throw error
    }
  }
  response.writeHead(404).end('Local fixture: file missing')
}

export async function serve(handler, port = 0) {
  checkWindow()
  const server = createServer((request, response) => {
    Promise.resolve(handler(new URL(request.url, 'http://127.0.0.1').pathname, response)).catch(
      () => response.writeHead(500).end('Local fixture error'),
    )
  })
  server.listen(port, '127.0.0.1')
  await once(server, 'listening')
  return {
    port: server.address().port,
    async close() {
      server.close()
      server.closeAllConnections()
      await once(server, 'close')
    },
  }
}

export async function readRelease(dir) {
  return /data-release="([a-f0-9]{20})"/.exec(await readFile(join(dir, 'index.html'), 'utf8'))[1]
}

export async function digestAssets(dir, release) {
  const base = join(dir, 'assets', release)
  const entries = await readdir(base, { recursive: true, withFileTypes: true })
  return Object.fromEntries(
    await Promise.all(
      entries
        .filter((entry) => entry.isFile())
        .map(async (entry) => {
          const path = join(entry.parentPath, entry.name)
          return [
            path.slice(dir.length + 1),
            createHash('sha256')
              .update(await readFile(path))
              .digest('hex'),
          ]
        }),
    ),
  )
}

export const matchesAssets = (page, files) =>
  evaluate(
    page,
    async (expected) => {
      const rows = await Promise.all(
        Object.entries(expected).map(async ([path, hash]) => {
          try {
            const response = await fetch(new URL(path, location.href))
            if (!response.ok) return false
            const bytes = new Uint8Array(
              await crypto.subtle.digest('SHA-256', await response.arrayBuffer()),
            )
            return (
              Array.from(bytes, (value) => value.toString(16).padStart(2, '0')).join('') === hash
            )
          } catch {
            return false
          }
        }),
      )
      return rows.every(Boolean)
    },
    files,
  )

export const cacheSnapshot = (page, prefixes, exact = []) =>
  evaluate(
    page,
    async (starts, names) => {
      const rows = []
      for (const key of (await caches.keys()).sort()) {
        if (!(starts.some((prefix) => key.startsWith(prefix)) || names.includes(key))) continue
        const cache = await caches.open(key)
        const requests = (await cache.keys()).sort((a, b) => a.url.localeCompare(b.url))
        const entries = await Promise.all(
          requests.map(async (request) => {
            const response = await cache.match(request)
            const bytes = new Uint8Array(
              await crypto.subtle.digest('SHA-256', await response.arrayBuffer()),
            )
            return [
              request.url,
              response.status,
              Array.from(bytes, (value) => value.toString(16).padStart(2, '0')).join(''),
            ]
          }),
        )
        rows.push([key, entries])
      }
      return rows
    },
    prefixes,
    exact,
  )
