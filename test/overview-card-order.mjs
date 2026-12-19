import assert from 'node:assert/strict'
import { mkdir, mkdtemp, rm, symlink, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { parseArgs } from 'node:util'
import { connectBrowser, waitFor } from './lib/cdp.mjs'
import { launchChrome } from './lib/chrome.mjs'
import { findFreePort } from './lib/ports.mjs'
import { createSingboxMockServer } from './lib/singbox-mock.mjs'
import { serveDirectory } from './lib/static-server.mjs'

const {
  values: { dist },
} = parseArgs({ options: { dist: { type: 'string' } } })
assert.ok(dist, 'Pass --dist pointing to the extracted production dist')
const key = 'config/overview-card-order'
const betaKey = 'nodekeep-beta/' + key
const legacy = [
  { card: 'ConnectionHistory', visible: false },
  { card: 'ProviderTrafficOverview', visible: true },
  { card: 'NetworkCard', visible: false },
  { card: 'RuleHitCountCard', visible: false },
  { card: 'ChartsCard', visible: true },
  { card: 'EarthGlobeCard', visible: false },
  { card: 'HonkStatsCard', visible: true },
  { card: 'TopologyCharts', visible: false },
]
const labels = {
  ConnectionHistory: 'Connection history',
  NetworkCard: 'Network card',
  ChartsCard: 'Charts card',
  EarthGlobeCard: 'Global connections',
  TopologyCharts: 'Topology charts',
}
const switches = '[role="dialog"].modal-open .setting-item input[type="checkbox"]'
const settings = '.btn.btn-circle.btn-sm.absolute.top-2.right-2'
const run = (page, fn, ...args) => page.evaluate('(' + fn + ')(...' + JSON.stringify(args) + ')')
const snapshot = (page) =>
  run(page, () =>
    Object.fromEntries(
      Object.keys(localStorage)
        .filter((k) => !k.startsWith('nodekeep-beta/'))
        .map((k) => [k, localStorage.getItem(k)]),
    ),
  )
const rows = (page) =>
  run(
    page,
    (selector) =>
      [...document.querySelectorAll(selector)].map((input) => [
        input.closest('.setting-item').querySelector('.setting-item-label').textContent.trim(),
        input.checked,
      ]),
    switches,
  )

async function wait(page, fn, ...args) {
  assert.notEqual(
    await waitFor(() => run(page, fn, ...args).catch(() => false), { timeout: 12000 }),
    null,
    String(fn),
  )
}

async function openSettings(page) {
  await wait(page, (selector) => !!document.querySelector(selector), settings)
  await run(page, (selector) => document.querySelector(selector).click(), settings)
  await wait(page, (selector) => !!document.querySelector(selector), switches)
}

async function verify(browser, url, port, stored) {
  const state = stored ? 'Beta already stored' : 'Stable inheritance'
  const page = await browser.newPage()
  try {
    const stableUrl = url + '/stable/seed.html'
    await page.goto(stableUrl)
    await wait(page, () => document.title === 'Stable storage fixture')
    const stable = {
      [key]: ' \r\n' + JSON.stringify(legacy, null, 2) + '\n ',
      'config/language': 'en-US',
      'config/auto-ip-check': 'false',
      'config/check-upgrade-core': 'false',
      'config/two-columns': 'false',
      'setup/api-list': '[{"type":"mihomo","host":"127.0.0.1","port":"9090"}]',
      'setup/active-uuid': '正式版',
      'cache/stable-sentinel': '  {"值":"é🚀"}\r\n',
    }
    const beta = {
      'nodekeep-beta/setup/api-list': JSON.stringify([
        {
          uuid: 'native',
          type: 'singbox',
          protocol: 'http',
          host: '127.0.0.1',
          port: String(port),
          password: 'native-secret',
          label: 'Native',
        },
      ]),
      'nodekeep-beta/setup/active-uuid': 'native',
    }
    // Distinguish the stored Beta order from the inherited stable order.
    const input = stored ? legacy.toReversed() : legacy
    if (stored) beta[betaKey] = JSON.stringify(input)
    await run(
      page,
      (entries) => {
        localStorage.clear()
        for (const [k, v] of Object.entries(entries)) localStorage.setItem(k, v)
      },
      { ...stable, ...beta },
    )
    assert.deepEqual(await snapshot(page), stable)

    // Catch even attempted writes of an identical unprefixed value.
    await page.call('Page.addScriptToEvaluateOnNewDocument', {
      source:
        '(' +
        (() => {
          window.stableWrites = []
          for (const method of ['setItem', 'removeItem', 'clear']) {
            const original = Storage.prototype[method]
            Storage.prototype[method] = function (...args) {
              if (this === localStorage && !String(args[0]).startsWith('nodekeep-beta/')) {
                window.stableWrites.push([method, args[0]])
              }
              return original.apply(this, args)
            }
          }
        }) +
        ')()',
    })
    const expected = input.filter(({ card }) => Object.hasOwn(labels, card))
    const assertState = async (order) => {
      assert.deepEqual(
        await rows(page),
        order.map(({ card, visible }) => [labels[card], visible]),
        state,
      )
      await wait(page, (k, v) => localStorage.getItem(k) === v, betaKey, JSON.stringify(order))
      assert.deepEqual(await snapshot(page), stable)
      assert.deepEqual(await page.evaluate('window.stableWrites'), [])
    }

    await page.goto(url + '/beta/#/overview')
    await openSettings(page)
    await assertState(expected)
    const index = expected.findIndex(({ card }) => card === 'NetworkCard')
    await run(
      page,
      (selector, i) => document.querySelectorAll(selector)[i].click(),
      switches,
      index,
    )
    const changed = expected.map((item, i) =>
      i === index ? { ...item, visible: !item.visible } : item,
    )
    await assertState(changed)
    await page.evaluate('window.beforeReload = true')
    await page.reload()
    await wait(page, () => window.beforeReload === undefined && Array.isArray(window.stableWrites))
    await openSettings(page)
    await assertState(changed)
    await page.goto(stableUrl)
    await wait(page, () => document.title === 'Stable storage fixture')
    assert.deepEqual(await snapshot(page), stable)
    console.log(
      'PASS',
      state,
      '| 8 → 5 switches in order, click + reload,',
      Object.keys(stable).length,
      'raw stable keys identical, zero stable writes',
    )
  } finally {
    await page.close()
  }
}

const root = await mkdtemp(join(tmpdir(), 'nk-overview-order-'))
let site, mock, chrome, browser
try {
  await mkdir(join(root, 'stable'))
  await writeFile(
    join(root, 'stable/seed.html'),
    '<!doctype html><title>Stable storage fixture</title>',
  )
  await symlink(resolve(dist), join(root, 'beta'), 'junction')
  site = await serveDirectory(root)
  mock = await createSingboxMockServer({ password: 'native-secret' })
  const port = await findFreePort()
  chrome = await launchChrome({
    port,
    args: [
      '--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1',
      '--no-proxy-server',
      '--disable-background-networking',
      '--disable-component-update',
      '--disable-sync',
    ],
  })
  const version = await fetch('http://127.0.0.1:' + port + '/json/version').then((res) =>
    res.json(),
  )
  console.log(version.Browser, resolve(dist))
  browser = await connectBrowser(port)
  await verify(browser, site.url, mock.port, false)
  await verify(browser, site.url, mock.port, true)
} finally {
  browser?.close()
  await chrome?.close()
  await mock?.close()
  await site?.close()
  await rm(root, { recursive: true, force: true })
}
