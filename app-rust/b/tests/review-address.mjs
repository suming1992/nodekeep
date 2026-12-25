import assert from 'node:assert/strict'
import { randomBytes } from 'node:crypto'
import { pathToFileURL } from 'node:url'
import { checkWindow, evaluate, launch, serve, serveFile, sleep } from './browser-fixture.mjs'

const [dist] = process.argv.slice(2)
const { createSingboxMockServer } = await import(pathToFileURL(process.env.NODEKEEP_SINGBOX_MOCK))
const token = randomBytes(24).toString('hex')
const key = 'nodekeep-rust-b/preferences-v1'
const records = []
const local = await serve((path, response) =>
  serveFile(dist, path.slice('/rust/'.length), response),
)
const origin = `http://127.0.0.1:${local.port}`
let edge, mock

// A negative page has no forwarded backend fetch or socket, even on the old build.
// A positive page forwards only the exact asserted destination to the loopback mock.
function sandbox(seed, allowed, password, backendKey) {
  localStorage.clear()
  for (const [name, value] of Object.entries(seed)) localStorage.setItem(name, value)
  const entries = Object.keys(seed).filter((name) => name !== backendKey)
  let writes = 0
  for (const method of ['setItem', 'removeItem', 'clear']) {
    const original = Storage.prototype[method]
    Storage.prototype[method] = function (...args) {
      if (this === localStorage && args[0] !== backendKey) writes++
      return original.apply(this, args)
    }
  }
  window.counts = { probe: 0, sockets: 0, mismatch: 0 }
  window.unchanged = () =>
    entries.every((name) => localStorage.getItem(name) === seed[name]) && writes === 0
  const send = window.fetch.bind(window)
  window.fetch = async (input, init) => {
    const req = input instanceof Request ? input : new Request(input, init)
    const url = new URL(req.url)
    if (req.method === 'GET' && url.origin === location.origin && !req.headers.has('authorization'))
      return send(req)
    window.counts.probe++
    const expected = allowed?.address + '/daemon.StartedService/GetVersion'
    if (!allowed) return Promise.resolve(new Response('', { status: 401 }))
    if (
      req.url !== expected ||
      req.headers.get('authorization') !== `Bearer ${password}` ||
      req.redirect !== 'error'
    ) {
      window.counts.mismatch++
      return Promise.resolve(new Response('', { status: 401 }))
    }
    const body = await req.arrayBuffer()
    return send(`${allowed.mock}/daemon.StartedService/GetVersion`, {
      method: req.method,
      headers: req.headers,
      body,
      redirect: req.redirect,
      signal: req.signal,
    })
  }
  const Socket = window.WebSocket
  window.WebSocket = class extends Socket {
    constructor(url, protocol) {
      window.counts.sockets++
      const prefix = allowed?.address.replace(/^http/, 'ws') + '/daemon.StartedService/'
      if (!allowed || !String(url).startsWith(prefix)) {
        window.counts.mismatch++
        throw new Error('Fixture blocked an unexpected socket')
      }
      super(
        `${allowed.mock.replace(/^http/, 'ws')}/daemon.StartedService/${String(url).slice(prefix.length)}`,
        protocol,
      )
    }
  }
}

async function run(name, { seed, action, allowed, check, route = '/setup' }) {
  checkWindow()
  const page = await edge.browser.newPage({
    init: [
      `(${sandbox})(${JSON.stringify(seed)},${JSON.stringify(allowed ?? null)},${JSON.stringify(token)},${JSON.stringify(key)})`,
    ],
  })
  try {
    await page.goto(`${origin}/rust/#${route}`)
    await page.waitFor('document.querySelector("#app")?.hasAttribute("data-running")')
    let actionFailed = false
    if (action)
      await action(page).catch(() => {
        actionFailed = true
      })
    if (allowed && !name.startsWith('invalid'))
      await page
        .waitFor('document.querySelector("#connection-status")?.dataset.phase === "online"', {
          timeout: 5000,
        })
        .catch(() => {})
    else await sleep(650)
    const details = await evaluate(
      page,
      (storageKey) => {
        const data = JSON.parse(localStorage.getItem(storageKey) || '{}')
        return {
          ...window.counts,
          oldBytesEqual: window.unchanged(),
          activeId: data.active_id ?? null,
          backendCount: data.backends?.length ?? 0,
          firstEndpoint: data.backends?.[0]?.endpoint,
          phase: document.querySelector('#connection-status')?.dataset.phase,
          feedback: document.querySelector('#feedback')?.textContent,
          formEndpoint: document.querySelector('#endpoint')?.value,
        }
      },
      key,
    )
    records.push({ name, pass: !actionFailed && check(details), actionFailed, ...details })
  } finally {
    await page.close()
  }
}

const importClick = (page) =>
  page.evaluate('document.querySelector("[data-action=import]").click()')
const good = { uuid: 'good', type: 'singbox', protocol: 'http', host: '127.0.0.1', password: token }
const legacy = (profile, active = profile.uuid) => ({
  'nodekeep-beta/setup/api-list': JSON.stringify([profile], null, 2) + '\n',
  'nodekeep-beta/setup/active-uuid': active,
  'nodekeep-beta/config/language': 'en-US',
  'setup/api-list': ' [] ',
  'setup/active-uuid': 'inherited-fixture',
})
const stored = (address, extra = {}) => ({
  [key]: JSON.stringify({
    language: 'English',
    active_id: 'stored',
    backends: [{ id: 'stored', endpoint: address, label: null, password: token }],
    ...extra,
  }),
})
const noConnections = (details) => details.probe === 0 && details.sockets === 0
const rejectedInput = (details) => noConnections(details) && /valid|检查/.test(details.feedback)
const submit = (page, value, password) =>
  evaluate(
    page,
    (endpoint, secret) => {
      document.querySelector('#endpoint').value = endpoint
      document.querySelector('#token').value = secret
      document
        .querySelector('#backend-form')
        .dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }))
    },
    value,
    password,
  )

try {
  edge = await launch('address')
  for (const host of ['', '   ']) {
    for (const secondaryPath of ['/x', '//x', '/x/api']) {
      for (const port of ['', '7777']) {
        const profile = { ...good, uuid: 'bad-current', host, secondaryPath, port }
        await run(`import ${host ? 'all spaces' : 'empty'} ${secondaryPath} ${port || 'no port'}`, {
          seed: legacy(profile),
          action: importClick,
          check: (d) =>
            noConnections(d) &&
            d.oldBytesEqual &&
            d.backendCount === 0 &&
            d.activeId === null &&
            /skip|invalid/i.test(d.feedback),
        })
      }
    }
  }
  const mixed = legacy({
    ...good,
    uuid: 'bad-current',
    protocol: 'https',
    host: '',
    secondaryPath: '/x/api',
  })
  mixed['nodekeep-beta/setup/api-list'] = JSON.stringify(
    [...JSON.parse(mixed['nodekeep-beta/setup/api-list']), good],
    null,
    2,
  )
  await run('invalid active UUID with a valid inactive record', {
    seed: mixed,
    action: importClick,
    check: (d) =>
      noConnections(d) &&
      d.oldBytesEqual &&
      d.backendCount === 1 &&
      d.activeId === null &&
      /skip|invalid/i.test(d.feedback),
  })
  for (const endpoint of [
    'http:///x/api',
    'http:////x',
    'http://  /x',
    'http://@x/api',
    'http://user@x/api',
    'ftp://x',
    'http://x:0',
    'http://x:65536',
    'http://127.1/api',
    'http://%78/api',
  ]) {
    await run(`persisted ${endpoint}`, {
      seed: stored(endpoint),
      check: (d) =>
        noConnections(d) &&
        d.firstEndpoint === endpoint &&
        d.formEndpoint === endpoint &&
        /invalid|无效/i.test(d.feedback),
    })
  }
  await run('persisted single endpoint', {
    seed: { [key]: JSON.stringify({ language: 'English', endpoint: 'http:///x/api' }) },
    check: (d) =>
      noConnections(d) && d.formEndpoint === 'http:///x/api' && /invalid|无效/i.test(d.feedback),
  })
  await run('invalid login submission', {
    seed: {},
    action: (page) => submit(page, 'http:///x/api', token),
    check: (d) => rejectedInput(d) && d.backendCount === 0,
  })

  checkWindow()
  mock = await createSingboxMockServer({ authToken: token })
  for (const [host, normalized, port, secondaryPath] of [
    ['127.0.0.1', '127.0.0.1', String(mock.port), ''],
    ['::1', '[::1]', String(mock.port), '/edge/api'],
    ['[::1]', '[::1]', '', '/edge/api'],
    ['localhost', 'localhost', String(mock.port), '/api'],
    ['LocalHost', 'localhost', '80', '//api'],
  ]) {
    const address = `http://${normalized}${port && port !== '80' ? `:${port}` : ''}${secondaryPath}`
    const before = mock.state.getVersionRequests.length
    await run(`valid import ${host} ${port || 'default'} ${secondaryPath || '/'}`, {
      seed: legacy({ ...good, host, port, secondaryPath }),
      action: importClick,
      allowed: { address, mock: mock.url },
      check: (d) =>
        d.oldBytesEqual &&
        d.activeId === good.uuid &&
        d.firstEndpoint === address &&
        d.phase === 'online' &&
        d.probe > 0 &&
        d.sockets === 4 &&
        d.mismatch === 0 &&
        mock.state.getVersionRequests.slice(before).some((r) => r.status === 0),
    })
  }
  await run('invalid edit reached from settings', {
    seed: stored(mock.url),
    route: '/settings',
    allowed: { address: mock.url, mock: mock.url },
    async action(page) {
      await page.waitFor('document.querySelector("#connection-status")?.dataset.phase === "online"')
      await page.evaluate('document.querySelector(\'a[href="#/setup"]\').click()')
      await page.waitFor('document.querySelector("#endpoint")')
      await page.evaluate('window.counts = { probe: 0, sockets: 0, mismatch: 0 }')
      await submit(page, 'http:////x', token)
    },
    check: (d) => rejectedInput(d) && d.firstEndpoint === mock.url && d.activeId === 'stored',
  })
  await run('repair saved invalid address with the same record ID', {
    seed: stored('http:///x/api'),
    allowed: { address: mock.url, mock: mock.url },
    action: (page) => submit(page, mock.url, token),
    check: (d) =>
      d.phase === 'online' &&
      d.probe === 1 &&
      d.sockets === 4 &&
      d.mismatch === 0 &&
      d.backendCount === 1 &&
      d.activeId === 'stored' &&
      d.firstEndpoint === mock.url,
  })
  console.log(JSON.stringify({ browser: edge.version, records }, null, 2))
  assert(
    records.every((record) => record.pass),
    `${records.filter((record) => !record.pass).length} address assertions failed`,
  )
} finally {
  await edge?.close()
  await mock?.close()
  await local.close()
}
