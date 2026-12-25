import assert from 'node:assert/strict'
import { mkdtemp, readFile, rm } from 'node:fs/promises'
import { join } from 'node:path'
import {
  cacheSnapshot,
  checkWindow,
  digestAssets,
  evaluate,
  launch,
  matchesAssets,
  readRelease,
  serve,
  serveFile,
  sleep,
} from './browser-fixture.mjs'

const fixture = JSON.parse(await readFile(process.argv[2], 'utf8'))
const mode = process.argv[3]
const mount = process.env.NODEKEEP_TEST_PREFIX ?? ''
const result = { mode, mount, observations: [] }
const started = `document.querySelector('#app[data-running]:not([hidden])') !== null`
const vueStarted = `(document.querySelector('#app')?.textContent.trim().length ?? 0) > 20`
let browser, edge, host, port, rust, vue, scopePrefix, deployment, profile
let octetStream = false
let gate
const navigated = (page) => page.waitFor(started)
const releaseAt = (page) => page.evaluate('document.documentElement.dataset.release')

async function packageAt(dir) {
  const id = await readRelease(dir)
  return { dir, id, assets: await digestAssets(dir, id) }
}

async function start() {
  host = await serve(async (pathname, response) => {
    if (pathname.startsWith(mount + '/vue/'))
      return serveFile(fixture.vue, pathname.slice(mount.length + 5), response)
    if (pathname === mount + '/outside') {
      return response
        .writeHead(200, { 'content-type': 'text/html' })
        .end('<!doctype html><title>Outside Rust</title>')
    }
    if (!pathname.startsWith(mount + '/rust/')) return response.writeHead(404).end()
    const file = pathname.slice(mount.length + 6)
    const wasm = file.endsWith('/dashboard_bg.wasm')
    if (wasm && gate) {
      gate.arrived = true
      await gate.promise
    }
    return serveFile(
      deployment.dir,
      file,
      response,
      wasm && octetStream ? 'application/octet-stream' : undefined,
    )
  }, port)
  port = host.port
  rust = `http://127.0.0.1:${port}${mount}/rust/`
  vue = `http://127.0.0.1:${port}${mount}/vue/`
  scopePrefix = `nodekeep-rust-b:${encodeURIComponent(rust)}:`
}

async function stop() {
  await host.close()
  host = null
  const refused = await fetch(rust).then(
    () => false,
    (error) => error.cause?.code === 'ECONNREFUSED',
  )
  assert.equal(refused, true, 'static server no longer accepts connections')
}

async function openRust(pkg, postfix = '') {
  const page = await browser.newPage()
  await page.goto(rust + postfix)
  await navigated(page)
  assert.equal(await releaseAt(page), pkg.id)
  return page
}

async function openVue() {
  const page = await browser.newPage()
  await page.goto(vue)
  await page.waitFor(vueStarted)
  await page.waitFor(
    'navigator.serviceWorker.getRegistration().then(reg => reg?.active?.state === "activated")',
  )
  await rememberRegistration(page, vue)
  return page
}

function rememberRegistration(page, scope = rust) {
  return evaluate(
    page,
    async (url) => {
      window.reg = await navigator.serviceWorker.getRegistration(url)
      window.previous = window.reg?.active
      return Boolean(window.reg)
    },
    scope,
  )
}

async function waitForActivation(page) {
  await page.waitFor(
    'window.reg.active !== window.previous && window.reg.active?.state === "activated"',
  )
}

async function update(page, next, state = 'activated') {
  checkWindow()
  deployment = next
  assert(await rememberRegistration(page))
  await page.evaluate('void window.reg.update().catch(console.error)')
  if (state === 'waiting') {
    await page.waitFor('window.reg.waiting?.state === "installed"')
    assert.equal(await page.evaluate('window.reg.active === window.previous'), true)
  } else {
    await waitForActivation(page)
  }
}

async function unchanged(page, pkg) {
  assert.equal(await releaseAt(page), pkg.id)
  assert.equal(await page.evaluate(started), true)
  assert(
    await matchesAssets(page, pkg.assets),
    `All ${Object.keys(pkg.assets).length} assets match ${pkg.id}`,
  )
}

async function cacheList(page, label, expected) {
  const entries = await evaluate(
    page,
    async (prefix) => {
      const result = []
      for (const key of await caches.keys()) {
        if (
          !key.startsWith(prefix) ||
          !/^(?:verified:)?[0-9a-f]{20}$/.test(key.slice(prefix.length))
        )
          continue
        const cache = await caches.open(key)
        const requests = await cache.keys()
        result.push({
          release: key.slice(-20),
          legacy: !key.startsWith(prefix + 'verified:'),
          rollover: requests.some((entry) => entry.url.endsWith('/.offline-rollover')),
          icons: requests.filter((entry) => entry.url.includes('/icons/')).length,
          assetEntries: requests.filter((entry) => entry.url.includes('/assets/')).length,
        })
      }
      return result
    },
    scopePrefix,
  )
  result.observations.push({ label, copies: entries.length, entries })
  console.error(`${label}: ${entries.map((entry) => entry.release).join(', ')}`)
  assert.deepEqual(
    entries.map((entry) => entry.release).sort(),
    expected.map((pkg) => pkg.id).sort(),
    label,
  )
  assert(
    entries.every((entry) => entry.icons === 9 && entry.assetEntries === 14),
    'complete icon and asset sets',
  )
  return entries
}

async function seedUnrelated(page) {
  const sentinels = [
    'unrelated-review-sentinel',
    scopePrefix + 'custom-cache',
    scopePrefix + 'verified:partial',
    `nodekeep-rust-b:${encodeURIComponent(new URL('../other/', rust).href)}:verified:${deployment.id}`,
  ]
  await evaluate(
    page,
    async (names) => {
      for (const name of names) await (await caches.open(name)).put('/sentinel', new Response(name))
    },
    sentinels,
  )
  const snapshot = () => cacheSnapshot(page, ['nodekeep-beta-'], sentinels)
  const initial = await snapshot()
  assert(initial.some(([key, files]) => key.startsWith('nodekeep-beta-') && files.length > 50))
  return async () =>
    assert.deepEqual(
      await snapshot(),
      initial,
      'Vue and all unrelated caches retain each byte and status',
    )
}

async function reload(page, pkg) {
  await page.evaluate('window.reviewBeforeReload = true')
  await page.call('Page.reload')
  await page.waitFor(`!window.reviewBeforeReload && (${started})`)
  assert.equal(await releaseAt(page), pkg.id)
  return pkg.id
}

async function octet(page, pkg) {
  const header = await evaluate(
    page,
    async (version) => {
      const response = await fetch(`./assets/${version}/dashboard_bg.wasm`)
      return response.headers.get('content-type')
    },
    pkg.id,
  )
  assert.equal(header, 'application/octet-stream')
  await unchanged(page, pkg)
  return header
}

async function rejectWith(page, expected) {
  const errors = []
  const listen = (method, event) => {
    if (method === 'ServiceWorker.workerErrorReported') errors.push(event.errorMessage.errorMessage)
  }
  page.on(listen)
  await page.call('ServiceWorker.enable')
  await rememberRegistration(page)
  await page.evaluate('void window.reg.update().catch(() => {})')
  // CDP can deliver the exception slightly after the redundant state.
  for (
    let attempt = 0;
    attempt < 30 && !errors.some((message) => message.includes(expected));
    attempt++
  )
    await sleep(50)
  assert(
    errors.some((message) => message.includes(expected)),
    `Worker errors: ${errors.join(' | ')}`,
  )
  return errors
}

async function rolling(releases, config, collision) {
  const [first, second, third, fourth, fifth] = releases
  octetStream = true
  deployment = first
  await start()
  const sibling = await openVue()
  const checkIsolation = await seedUnrelated(sibling)
  const old = await openRust(first)
  await old.waitFor('navigator.serviceWorker.controller?.state === "activated"')
  const history = await openRust(first, '?history')
  await history.waitFor('navigator.serviceWorker.controller?.state === "activated"')
  await history.call('Page.addScriptToEvaluateOnNewDocument', {
    source:
      'addEventListener("pageshow", event => { window.restoredFromHistoryCache = event.persisted })',
  })
  await cacheList(sibling, 'release 1', [first])
  const onlineMime = await octet(old, first)
  await stop()
  const offline = await openRust(first, 'index.html?octet-offline')
  const offlineMime = await octet(offline, first)
  await offline.close()
  result.observations.push({
    label: 'octet-stream with server online and stopped',
    onlineMime,
    offlineMime,
    release: first.id,
  })
  await start()
  octetStream = false

  const nextAssets = { arrived: false }
  nextAssets.promise = new Promise((resolve) => {
    nextAssets.resume = resolve
  })
  gate = nextAssets
  await rememberRegistration(old)
  deployment = second
  const early = await openRust(first, '?before-worker-activation')
  try {
    for (let attempt = 0; attempt < 100 && !nextAssets.arrived; attempt++) await sleep(50)
    assert(
      nextAssets.arrived,
      'the first navigation started an install with WASM held at the server',
    )
    const earlyRelease = await reload(early, first)
    nextAssets.resume()
    gate = null
    await waitForActivation(old)
    const beforeRefresh = await releaseAt(early)
    assert.equal(beforeRefresh, first.id)
    const afterActivation = await openRust(second, '?after-worker-activation')
    const refreshed = await reload(early, second)
    result.observations.push({
      label: 'navigation and refresh timing with an immediate update',
      firstNavigation: first.id,
      firstRefreshBeforeActivation: earlyRelease,
      earlierTabAfterActivation: beforeRefresh,
      firstNavigationAfterActivation: await releaseAt(afterActivation),
      firstRefreshAfterActivation: refreshed,
    })
    await afterActivation.close()
  } finally {
    nextAssets.resume()
    gate = null
  }
  await cacheList(sibling, 'release 2', [first, second])
  await unchanged(old, first)

  await update(early, third)
  const three = await openRust(third)
  await cacheList(sibling, 'release 3', [first, second, third])
  await unchanged(early, second)
  await update(three, fourth, 'waiting')
  const blocked = await cacheList(sibling, 'release 4 waits at capacity', [
    first,
    second,
    third,
    fourth,
  ])
  assert.deepEqual(
    blocked.filter((entry) => entry.rollover).map((entry) => entry.release),
    [fourth.id],
  )
  const waitingTab = await openRust(third, '?while-rollover-waits')
  await reload(waitingTab, third)
  await waitingTab.close()
  await history.goto(new URL(mount + '/outside', rust).href)
  await history.waitFor('document.title === "Outside Rust"')

  deployment = fifth
  const errors = await rejectWith(three, 'waiting for an earlier update')
  assert.equal(await three.evaluate('window.reg.waiting?.state'), 'installed')
  await cacheList(sibling, 'release 5 cannot displace the waiting release', [
    first,
    second,
    third,
    fourth,
  ])
  result.observations.push({ label: 'second candidate rejection', errors })

  await three.call('ServiceWorker.stopAllWorkers')
  await stop()
  await unchanged(old, first)
  await unchanged(early, second)
  await unchanged(three, third)
  assert.equal(await three.evaluate('window.reg.waiting?.state'), 'installed')
  await rememberRegistration(sibling)
  await old.close()
  await early.close()
  await three.close()
  await waitForActivation(sibling)
  await cacheList(sibling, 'release 4 activates offline and removes three prior icon caches', [
    fourth,
  ])
  await checkIsolation()
  const historyReasons = []
  history.on((method, event) => {
    if (method === 'Page.backForwardCacheNotUsed') {
      historyReasons.push(...event.notRestoredExplanations.map((item) => item.reason))
    }
  })
  await history.evaluate('window.history.back()')
  await navigated(history)
  await unchanged(history, fourth)
  result.observations.push({
    label: 'back navigation after rollover and real server shutdown',
    release: await releaseAt(history),
    restoredFromHistoryCache: await history.evaluate('window.restoredFromHistoryCache ?? null'),
    historyReasons,
  })
  await history.close()
  const four = await openRust(fourth, '?rollover-offline')
  await unchanged(four, fourth)
  await four.close()
  deployment = fourth
  await start()
  const reopened = await openRust(fourth, '?network-restored')
  await update(reopened, fifth)
  const five = await openRust(fifth)
  await cacheList(sibling, 'release 5', [fourth, fifth])
  await unchanged(reopened, fourth)

  deployment = collision
  const beforeCollision = await cacheSnapshot(five, [scopePrefix])
  const collisionErrors = await rejectWith(
    five,
    `did not verify ./assets/${fourth.id}/icons/icon.svg`,
  )
  assert.deepEqual(await cacheSnapshot(five, [scopePrefix]), beforeCollision)
  await unchanged(reopened, fourth)
  result.observations.push({
    label: 'same identifier with different icon bytes',
    errors: collisionErrors,
  })
  await update(five, fourth)
  const rollback = await openRust(fourth)
  await cacheList(sibling, 'byte-identical rollback reuses a release cache', [fourth, fifth])
  await unchanged(five, fifth)

  const ordinaryAssets = Object.values(first.assets).sort()
  assert.deepEqual(Object.values(config.assets).sort(), ordinaryAssets)
  assert.notEqual(config.id, first.id)
  await update(rollback, config)
  const configured = await openRust(config)
  assert.equal(
    await configured.evaluate('document.getElementById("vue-return").getAttribute("href")'),
    '../vue/#/proxies',
  )
  await cacheList(sibling, 'same assets with a different Vue return path get a distinct release', [
    fourth,
    fifth,
    config,
  ])
  await checkIsolation()
  await stop()
  await edge.close()
  edge = await launch(mode, profile)
  browser = edge.browser
  const restarted = await openRust(config, '?browser-restarted-offline')
  await unchanged(restarted, config)
  await cacheList(await openVue(), 'same profile after full browser restart offline', [
    fourth,
    fifth,
    config,
  ])
}

async function migrate(legacy, prior, current) {
  deployment = legacy
  await start()
  const sibling = await openVue()
  const veryOld = await openRust(legacy)
  await veryOld.waitFor('navigator.serviceWorker.controller?.state === "activated"')
  // The historical worker deleted every cache with its prefix on activation.
  const checkIsolation = await seedUnrelated(sibling)
  const tabs = [veryOld]
  await cacheList(sibling, 'historical e47b3e2 cache', [legacy])
  const deployed = [legacy]
  for (const oldPackage of prior) {
    await update(tabs.at(-1), oldPackage)
    tabs.push(await openRust(oldPackage))
    deployed.push(oldPackage)
    await cacheList(sibling, 'historical unbounded install', deployed)
  }
  const last = tabs.at(-1)
  await update(last, current, 'waiting')
  const waiting = await cacheList(
    sibling,
    'inherited overage remains while unidentified old tabs are still open',
    [...deployed, current],
  )
  assert(waiting[0].legacy && waiting[0].release === legacy.id)
  await last.call('ServiceWorker.enable')
  await last.call('ServiceWorker.stopAllWorkers')
  await stop()
  for (const [i, tab] of tabs.entries()) await unchanged(tab, deployed[i])
  await rememberRegistration(sibling)
  for (const tab of tabs) await tab.close()
  await waitForActivation(sibling)
  await cacheList(
    sibling,
    'all inherited verified and legacy icon caches removed after quiescence',
    [current],
  )
  await checkIsolation()
  const migrated = await openRust(current, 'index.html?first-post-migration')
  await unchanged(migrated, current)
}

async function recoverRollover(oldReleases, next, completed) {
  const [first, second, third, interrupted] = oldReleases
  deployment = first
  await start()
  const sibling = await openVue()
  const checkIsolation = await seedUnrelated(sibling)
  const tabs = [await openRust(first)]
  await tabs[0].waitFor('navigator.serviceWorker.controller?.state === "activated"')
  for (const pkg of [second, third]) {
    await update(tabs.at(-1), pkg)
    tabs.push(await openRust(pkg))
  }
  let active = third
  if (completed) {
    await update(tabs.at(-1), interrupted, 'waiting')
    await rememberRegistration(sibling)
    for (const tab of tabs) await tab.close()
    await waitForActivation(sibling)
    active = interrupted
    tabs.splice(0, tabs.length, await openRust(active))
  }
  await rememberRegistration(sibling)
  const previous = await cacheSnapshot(sibling, [scopePrefix])
  const stagedKey = scopePrefix + 'verified:' + interrupted.id
  const assetPath = `assets/${interrupted.id}/boot.js`
  await evaluate(
    sibling,
    async (key, base, file, bytes, complete) => {
      const cache = await caches.open(key)
      if (!complete) {
        await cache.put(
          new URL(file, base),
          new Response(
            Uint8Array.from(atob(bytes), (byte) => byte.charCodeAt(0)),
            { headers: { 'content-type': 'text/javascript' } },
          ),
        )
      }
      await cache.put(new URL('.offline-rollover', base), new Response())
    },
    stagedKey,
    rust,
    assetPath,
    (await readFile(join(interrupted.dir, assetPath))).toString('base64'),
    completed,
  )
  const seeded = await cacheSnapshot(sibling, [scopePrefix])
  const stagedFiles = seeded.find(([key]) => key === stagedKey)[1]
  assert(stagedFiles.some(([url]) => url.endsWith('/.offline-rollover')))
  assert.equal(
    stagedFiles.some(([url]) => url === rust + 'index.html'),
    completed,
  )
  assert.equal(await sibling.evaluate('window.reg.active?.state'), 'activated')
  assert.equal(
    await sibling.evaluate('window.reg.waiting === null && window.reg.installing === null'),
    true,
  )
  result.observations.push({
    label: 'interrupted cache before an ordinary update',
    active: active.id,
    seeded,
  })

  deployment = next
  const beforeSwitch = await openRust(active, '?ordinary-rollover-recovery')
  if (completed) {
    await waitForActivation(sibling)
    await cacheList(sibling, 'leftover marker on a committed release does not block Y', [
      interrupted,
      next,
    ])
    const retained = (await cacheSnapshot(sibling, [scopePrefix])).find(
      ([key]) => key === stagedKey,
    )
    assert.deepEqual(
      retained,
      seeded.find(([key]) => key === stagedKey),
    )
    await stop()
    await unchanged(tabs[0], interrupted)
  } else {
    await sibling.waitFor('window.reg.waiting?.state === "installed"')
    await cacheList(sibling, 'incomplete X reclaimed before Y occupies the temporary slot', [
      first,
      second,
      third,
      next,
    ])
    const retained = (await cacheSnapshot(sibling, [scopePrefix])).filter(
      ([key]) => !key.endsWith(next.id),
    )
    assert.deepEqual(retained, previous)
    await stop()
    const offlineOld = await openRust(active, '?offline-while-Y-waits')
    await unchanged(offlineOld, active)
    for (const [position, tab] of tabs.entries()) await unchanged(tab, oldReleases[position])
    for (const tab of [...tabs, beforeSwitch, offlineOld]) await tab.close()
    await waitForActivation(sibling)
    await cacheList(sibling, 'Y activates offline and reclaims the three outgoing releases', [next])
  }
  const offline = await openRust(next, '?offline-recovery')
  await unchanged(offline, next)
  await checkIsolation()
}

try {
  checkWindow()
  profile = await mkdtemp(join(process.env.NODEKEEP_EVIDENCE, `profile-${mode}-`))
  edge = await launch(mode, profile)
  browser = edge.browser
  result.browser = edge.version
  if (mode === 'rolling') {
    await rolling(
      await Promise.all(fixture.releases.map(packageAt)),
      await packageAt(fixture.configOnly),
      await packageAt(fixture.collision),
    )
  } else if (mode === 'recovery-orphan' || mode === 'recovery-active') {
    await recoverRollover(
      await Promise.all(fixture.rolloverBase.map(packageAt)),
      await packageAt(fixture.releases[0]),
      mode === 'recovery-active',
    )
  } else {
    assert.equal(mode, 'migration')
    await migrate(
      await packageAt(fixture.legacy),
      await Promise.all(fixture.prior.map(packageAt)),
      await packageAt(fixture.releases[0]),
    )
  }
} catch (error) {
  result.error = error.stack
  process.exitCode = 1
} finally {
  await edge?.close()
  await host?.close()
  if (profile) await rm(profile, { recursive: true, force: true })
  console.log(JSON.stringify(result, null, 2))
}
