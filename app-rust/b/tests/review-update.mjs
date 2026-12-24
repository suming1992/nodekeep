import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readdir, readFile } from 'node:fs/promises'
import { join } from 'node:path'
import { checkWindow, evaluate, launch, serve, serveFile, sleep } from './browser-fixture.mjs'

const [activeDir, candidateDir, vueDir, matrix = 'all'] = process.argv.slice(2)
const preProtection = process.env.NODEKEEP_LEGACY_TRANSITION === '1'
const prefix = process.env.NODEKEEP_TEST_PREFIX ?? ''
const fileFaults = ['missing-file', 'html-wasm', 'wrong-wasm-bytes', 'truncated-wasm']
const faults = [...fileFaults, 'index-503', 'index-404', 'wrong-index-version', 'wrong-index-bytes']
const selected = matrix === 'all' ? faults : matrix.split(',')
for (const fault of selected) assert(faults.includes(fault), `Unknown fault ${fault}`)
const [current, next] = await Promise.all([activeDir, candidateDir].map(async dir =>
  /data-release="([a-f0-9]{20})"/.exec(await readFile(join(dir, 'index.html'), 'utf8'))[1]))
assert.notEqual(current, next)
const oldAssets = await digestAssets(activeDir, current)
const newAssets = await digestAssets(candidateDir, next)
const vueEntry = /src="\.\/(assets\/index-[\w-]+\.js)"/.exec(await readFile(join(vueDir, 'index.html'), 'utf8'))[1]
const inert = (status, tag = '') => `<!doctype html><html ${tag}><title>Local fault</title><p>Local fault ${status}</p></html>`
const results = []
let browser

async function digestAssets(dir, release) {
  const base = `assets/${release}`
  return Object.fromEntries(await Promise.all((await readdir(join(dir, base), { recursive: true, withFileTypes: true }))
    .filter(entry => entry.isFile()).map(async entry => {
      const path = join(entry.parentPath, entry.name)
      return [path.slice(dir.length + 1), createHash('sha256').update(await readFile(path)).digest('hex')]
    })))
}

const started = `(document.querySelector('#app[data-running]:not([hidden])') !== null)`
const vueStarted = `!![...document.scripts].find(s=>s.src.endsWith(${JSON.stringify('/' + vueEntry)})) && (document.querySelector('#app')?.textContent.trim().length ?? 0) > 20`

async function snapshot(page) {
  return evaluate(page, async () => {
    const rows = []
    for (const key of (await caches.keys()).sort()) {
      if (!(key.startsWith('nodekeep-beta-') || key === 'unrelated-review-sentinel')) continue
      const cache = await caches.open(key)
      const requests = (await cache.keys()).sort((a, b) => a.url.localeCompare(b.url))
      const entries = await Promise.all(requests.map(async request => {
        const response = await cache.match(request)
        const hash = await crypto.subtle.digest('SHA-256', await response.arrayBuffer())
        return [request.url, response.status, Array.from(new Uint8Array(hash))]
      }))
      rows.push([key, entries])
    }
    return rows
  })
}

const matches = (page, files) => evaluate(page, async expected => {
  const rows = await Promise.all(Object.entries(expected).map(async ([path, hash]) => {
    try {
      const response = await fetch(new URL(path, location.href))
      if (!response.ok) return false
      const bytes = new Uint8Array(await crypto.subtle.digest('SHA-256', await response.arrayBuffer()))
      return Array.from(bytes, value => value.toString(16).padStart(2, '0')).join('') === hash
    } catch { return false }
  }))
  return rows.every(Boolean)
}, files)

function check(name, condition, result) {
  result.checks[name] = Boolean(condition)
}

async function openRust(url, expected, timeout = 5000) {
  checkWindow()
  const page = await browser.newPage()
  let documentStatus
  page.on((method, event) => {
    if (method === 'Network.responseReceived' && event.type === 'Document') documentStatus = event.response.status
  })
  await page.goto(url)
  await page.waitFor(`${started} || !!document.querySelector('#recovery[data-failure]') || document.title === 'Local fault'`, { timeout }).catch(() => {})
  const observed = await page.evaluate(`({release: document.documentElement.dataset.release, started: ${started}, failure: document.querySelector('#recovery[data-failure]')?.dataset.failure, title: document.title, message: document.querySelector('#recovery[data-failure] #recovery-message')?.textContent})`)
  return { page, documentStatus, observed, pass: observed.started && observed.release === expected }
}

async function requestUpdate(page, url) {
  checkWindow()
  await evaluate(page, async directory => {
    const reg = await navigator.serviceWorker.getRegistration(directory)
    window.reviewRegistration = reg
    window.reviewPreviousWorker = reg.active
    await reg.update().catch(() => {})
  }, url)
  await page.waitFor('window.reviewRegistration.installing === null && window.reviewRegistration.active?.state === "activated"', { timeout: 10000 }).catch(() => {})
  return page.evaluate('window.reviewRegistration.active !== window.reviewPreviousWorker')
}

for (const fault of selected) {
  const result = { fault, current, next, prefix, preProtection, checks: {} }
  results.push(result)
  let deploying = false
  let broken = true
  let requests = 0
  const handler = async (path, res) => {
    if (!path.startsWith(`${prefix}/`)) return res.writeHead(404).end(inert(404))
    path = path.slice(prefix.length)
    if (path.startsWith('/vue/')) return serveFile(vueDir, path.slice(5), res)
    if (!path.startsWith('/rust/')) return res.writeHead(404).end(inert(404))
    const file = path.slice(6)
    if (deploying && broken) {
      if (file.endsWith('/dashboard_bg.wasm') && fileFaults.includes(fault)) {
        requests++
        const status = fault === 'missing-file' ? 404 : 200
        if (fault === 'wrong-wasm-bytes') {
          // A valid, different WASM module, served with the expected media type.
          return res.writeHead(200, { 'content-type': 'application/wasm', 'cache-control': 'no-store' })
            .end(Buffer.from([0, 97, 115, 109, 1, 0, 0, 0]))
        }
        if (fault === 'truncated-wasm') {
          res.writeHead(200, { 'content-type': 'application/wasm', 'content-length': '16', connection: 'close' })
          res.flushHeaders()
          res.end(Buffer.from([0, 97, 115, 109, 1, 0, 0, 0]))
          return
        }
        return res.writeHead(status, { 'content-type': 'text/html', 'cache-control': 'no-store' }).end(inert(status))
      }
      if ((!file || file === 'index.html') && !fileFaults.includes(fault)) {
        requests++
        const status = fault === 'index-503' ? 503 : fault === 'index-404' ? 404 : 200
        const tag = fault === 'wrong-index-version' ? `data-release="${current}"` : `data-release="${next}"`
        return res.writeHead(status, { 'content-type': 'text/html', 'cache-control': 'no-store' }).end(inert(status, tag))
      }
    }
    return serveFile(deploying ? candidateDir : activeDir, file, res)
  }
  let edge, host
  try {
    host = await serve(handler)
    const { port } = host
    const origin = `http://127.0.0.1:${port}`
    const rust = origin + prefix + '/rust/'
    const vue = origin + prefix + '/vue/'
    edge = await launch(`update-${fault}`)
    browser = edge.browser
    result.browser = edge.version
    const sibling = await browser.newPage()
    await sibling.goto(vue)
    await sibling.waitFor(vueStarted)
    await sibling.waitFor('navigator.serviceWorker.getRegistration().then(r => r?.active?.state === "activated")')
    await evaluate(sibling, async () => (await caches.open('unrelated-review-sentinel')).put('/sentinel', new Response('keep')))
    const oldVue = await snapshot(sibling)
    assert(oldVue.some(([name, entries]) => name.startsWith('nodekeep-beta-') && entries.length > 50), 'product Vue cache installed')
    const { page: oldTab, pass: initialPass } = await openRust(rust, current)
    assert(initialPass, 'initial Rust app installed')
    await oldTab.waitFor('navigator.serviceWorker.controller?.state === "activated"')
    check('initial old assets', await matches(oldTab, oldAssets), result)

    deploying = true
    const switchedDuringFault = await requestUpdate(oldTab, rust)
    const online = await openRust(rust + '?fault=online', current)
    result.online = { ...online.observed, status: online.documentStatus, switchedDuringFault }
    check('fault reached the server', requests > 0, result)
    if (preProtection) check('legacy worker can still expose bad online entry before protection', !online.pass, result)
    else check('old release opens while broken server is online', online.pass, result)
    check('candidate did not activate or retain a cache', !switchedDuringFault && await evaluate(oldTab, async release =>
      (await caches.keys()).every(key => !key.endsWith(release)), next), result)
    await online.page.close()

    await host.close()
    host = null
    const unreachable = await fetch(rust).then(() => false, error => error.cause?.code === 'ECONNREFUSED')
    check('listener actually stopped', unreachable, result)
    const offline = await openRust(rust + 'index.html?fault=offline', current)
    result.offline = offline.observed
    check('old release opens with server stopped', offline.pass, result)
    check('existing old tab retains asset bytes during fault', await matches(oldTab, oldAssets), result)
    await offline.page.close()
    const offlineVue = await browser.newPage()
    await offlineVue.goto(vue + '?server-stopped=1')
    check('Vue opens with server stopped', await offlineVue.waitFor(vueStarted, { timeout: 4000 }).then(Boolean, () => false), result)
    await offlineVue.close()

    // A different origin has no installed Rust release.
    const freshOriginHost = await serve(handler)
    try {
      const first = await openRust(`http://127.0.0.1:${freshOriginHost.port}${prefix}/rust/`, next)
      result.firstVisit = { ...first.observed, status: first.documentStatus }
      check('first visit shows a failure without an installed release', !first.pass && (first.observed.title === 'Local fault' || first.observed.failure === 'load'), result)
      await first.page.close()
    } finally { await freshOriginHost.close() }
    broken = false
    host = await serve(handler, port)
    result.repairTrigger = 'normal navigation'
    let repaired
    for (let attempt = 0; attempt < 3; attempt++) {
      repaired = await openRust(`${rust}?repaired=${attempt}`, next)
      if (repaired.pass || attempt === 2) break
      await repaired.page.close()
      await sleep(400)
    }
    result.repaired = repaired.observed
    await oldTab.waitFor('window.reviewRegistration.active !== window.reviewPreviousWorker && window.reviewRegistration.active?.state === "activated"', { timeout: 6000 }).catch(() => {})
    check('fixed origin upgrades without clearing cache', repaired.pass && await matches(repaired.page, newAssets), result)
    check('existing old tab keeps its release after upgrade', await oldTab.evaluate('document.documentElement.dataset.release') === current && await matches(oldTab, oldAssets), result)
    check('Vue and sentinel cache bytes remain equal', JSON.stringify(await snapshot(sibling)) === JSON.stringify(oldVue), result)
    await host.close()
    host = null
    const repairedOffline = await openRust(rust + '?repaired=offline', next)
    check('upgraded release opens offline', repairedOffline.pass, result)
    check('old assets still resolve offline after upgrade', await matches(oldTab, oldAssets), result)
  } catch (error) {
    result.error = error.message
  } finally {
    await edge?.close()
    await host?.close()
  }
}

console.log(JSON.stringify(results, null, 2))
assert(results.every(result => !result.error && Object.values(result.checks).every(Boolean)), 'Update fallback assertions failed')
