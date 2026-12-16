/*
 * M3 本地 Clash API 模拟服务：覆盖 Mihomo 与 sing-box Clash API 两条路径。
 *
 * 只监听 127.0.0.1，提供：
 *   - /version、/proxies、/proxies/{group}、/proxies/{name}/delay、/group/{group}/delay
 *   - /rules（可配置 200 / 404 / 405 / 501）、/providers/*、/configs
 *   - /connections（DELETE 单连接 / 全部）与 WS snapshot
 *   - /traffic、/memory、/logs WS 推送
 * 全部为合成数据，不访问真实服务。
 */
import { createHash } from 'node:crypto'
import { createServer } from 'node:http'

export const M3_CLASH_CONFIG = {
  port: 7890,
  'socks-port': 7891,
  'mixed-port': 7890,
  mode: 'rule',
  'log-level': 'info',
  'allow-lan': false,
  tun: { enable: false, stack: 'gVisor' },
  'mode-list': ['rule', 'global', 'direct'],
}

export const createClashProxies = (groupName = 'ClashGroup', initial = 'Node-A') => {
  const now = new Date().toISOString()

  return {
    GLOBAL: {
      name: 'GLOBAL',
      type: 'Selector',
      now: groupName,
      all: [groupName, 'Node-A', 'Node-B', 'DIRECT'],
      history: [],
      alive: true,
    },
    [groupName]: {
      name: groupName,
      type: 'Selector',
      now: initial,
      all: ['Node-A', 'Node-B', 'DIRECT'],
      history: [{ time: now, delay: 80 }],
      alive: true,
      udp: true,
      hidden: false,
    },
    'Node-A': {
      name: 'Node-A',
      type: 'Vmess',
      history: [{ time: now, delay: 50 }],
      alive: true,
      udp: true,
    },
    'Node-B': {
      name: 'Node-B',
      type: 'Vmess',
      history: [{ time: now, delay: 120 }],
      alive: true,
      udp: true,
    },
    DIRECT: { name: 'DIRECT', type: 'Direct', history: [], alive: true, udp: true },
  }
}

export const createClashConnections = () => {
  const now = Date.now()

  return [
    {
      id: 'clash-conn-1',
      metadata: {
        network: 'tcp',
        type: 'HTTP',
        sourceIP: '192.168.1.10',
        sourcePort: '52000',
        destinationIP: '93.184.216.34',
        destinationPort: '443',
        host: 'clash.example',
        dnsMode: 'normal',
        inboundName: 'mixed-in',
        inboundPort: 7890,
        processPath: '/usr/bin/curl',
        sniffHost: '',
      },
      upload: 1024,
      download: 2048,
      start: new Date(now - 30000).toISOString(),
      chains: ['ClashGroup', 'Node-A'],
      rule: 'DomainSuffix',
      rulePayload: 'clash.example',
    },
    {
      id: 'clash-conn-2',
      metadata: {
        network: 'tcp',
        type: 'HTTPS',
        sourceIP: '192.168.1.11',
        sourcePort: '52001',
        destinationIP: '10.0.0.2',
        destinationPort: '443',
        host: 'clash2.example',
        dnsMode: 'normal',
        inboundName: 'mixed-in',
        inboundPort: 7890,
        processPath: '/usr/bin/wget',
        sniffHost: '',
      },
      upload: 2048,
      download: 4096,
      start: new Date(now - 12000).toISOString(),
      chains: ['ClashGroup', 'Node-B'],
      rule: 'Domain',
      rulePayload: 'clash2.example',
    },
  ]
}

export const createClashRules = (proxy = 'ClashGroup') => [
  {
    type: 'DOMAIN-SUFFIX',
    payload: 'clash.example',
    proxy,
    size: -1,
    uuid: 'rule-1',
    extra: { hitCount: 3, missCount: 1 },
  },
  {
    type: 'DOMAIN',
    payload: 'clash2.example',
    proxy,
    size: -1,
    uuid: 'rule-2',
    extra: { hitCount: 1, missCount: 2 },
  },
]

const encodeWsFrame = (opcode, payload) => {
  const data = Buffer.isBuffer(payload) ? payload : Buffer.from(payload)
  let header

  if (data.length < 126) {
    header = Buffer.from([0x80 | opcode, data.length])
  } else if (data.length <= 0xffff) {
    header = Buffer.alloc(4)
    header[0] = 0x80 | opcode
    header[1] = 126
    header.writeUInt16BE(data.length, 2)
  } else {
    header = Buffer.alloc(10)
    header[0] = 0x80 | opcode
    header[1] = 127
    header.writeBigUInt64BE(BigInt(data.length), 2)
  }

  return Buffer.concat([header, data])
}

const readBody = (req) =>
  new Promise((resolve) => {
    let body = ''
    req.on('data', (chunk) => {
      body += chunk
    })
    req.on('end', () => {
      try {
        resolve(body ? JSON.parse(body) : {})
      } catch {
        resolve({})
      }
    })
  })

export const createClashM3Mock = async ({
  version = { version: 'v1.19.0', meta: true },
  groupName = 'ClashGroup',
  initial = 'Node-A',
  rulesStatus = 200,
  upgradeUIStatus = 200,
  rules = createClashRules(groupName),
  ruleProviders = {},
  connections = createClashConnections(),
  delayValue = 123,
  closeConnectionMode = 'confirm',
} = {}) => {
  const state = {
    version: { ...version },
    requests: [],
    writes: [],
    proxies: createClashProxies(groupName, initial),
    rulesStatus,
    rules: structuredClone(rules),
    ruleProviders: structuredClone(ruleProviders),
    connections: structuredClone(connections),
    closedConnections: [],
    delayRequests: [],
    closeRequests: [],
    wsConnections: [],
    pushCounts: { traffic: 0, memory: 0, connections: 0, logs: 0 },
    control: {
      delayValue,
      delayFailureStatus: 0,
      closeConnectionMode,
      closeFailureStatus: 500,
      memoryInuse: 1048576,
      downloadTotal: 3072,
      uploadTotal: 3072,
    },
  }

  const CORS = {
    'access-control-allow-origin': '*',
    'access-control-allow-headers': '*',
    'access-control-allow-methods': 'GET, PUT, POST, PATCH, DELETE, OPTIONS',
  }
  const sockets = new Set()
  const json = (res, body, status = 200) => {
    res.writeHead(status, { 'content-type': 'application/json', ...CORS })
    res.end(body === undefined ? '' : JSON.stringify(body))
  }
  let nextWsId = 1

  const broadcast = (type, payload) => {
    let sent = 0
    const frame = encodeWsFrame(0x1, JSON.stringify(payload))

    for (const conn of state.wsConnections) {
      if (!conn.open || conn.type !== type) continue
      try {
        conn.socket.write(frame)
        conn.sentCount += 1
        sent += 1
      } catch {
        conn.open = false
      }
    }
    return sent
  }

  const connectionsSnapshot = () => ({
    connections: structuredClone(state.connections),
    downloadTotal: state.control.downloadTotal,
    uploadTotal: state.control.uploadTotal,
  })

  const pushConnectionsSnapshot = (snapshot) => {
    if (snapshot) {
      if (Array.isArray(snapshot.connections)) {
        state.connections = structuredClone(snapshot.connections)
      }
      if (typeof snapshot.downloadTotal === 'number') {
        state.control.downloadTotal = snapshot.downloadTotal
      }
      if (typeof snapshot.uploadTotal === 'number') {
        state.control.uploadTotal = snapshot.uploadTotal
      }
    }
    state.pushCounts.connections += 1
    return broadcast('connections', connectionsSnapshot())
  }

  const pushTraffic = (sample) => {
    state.pushCounts.traffic += 1
    return broadcast('traffic', sample)
  }

  const pushMemory = (sample) => {
    state.pushCounts.memory += 1
    return broadcast('memory', sample)
  }

  const pushLog = (log) => {
    state.pushCounts.logs += 1
    return broadcast('logs', log)
  }

  const pushLogs = (logs) => logs.map((log) => pushLog(log))

  const dropWs = (type) => {
    let dropped = 0

    for (const conn of state.wsConnections) {
      if (!conn.open) continue
      if (type && conn.type !== type) continue
      conn.open = false
      conn.closedAt = Date.now()
      try {
        conn.socket.destroy()
      } catch {}
      dropped += 1
    }
    return dropped
  }

  const server = createServer(async (req, res) => {
    const url = new URL(req.url, 'http://localhost')

    if (req.method === 'OPTIONS') {
      res.writeHead(204, CORS)
      res.end()
      return
    }

    const record = {
      method: req.method,
      path: url.pathname,
      search: url.search,
      query: Object.fromEntries(url.searchParams.entries()),
      authorization: req.headers.authorization || '',
      body: null,
      status: null,
    }

    state.requests.push(record)

    if (url.pathname === '/version') {
      record.status = 200
      return json(res, state.version)
    }
    if (url.pathname === '/configs' && req.method === 'GET') {
      record.status = 200
      return json(res, M3_CLASH_CONFIG)
    }
    if (url.pathname === '/proxies' && req.method === 'GET') {
      record.status = 200
      return json(res, { proxies: state.proxies })
    }
    if (url.pathname.startsWith('/proxies/')) {
      const rest = decodeURIComponent(url.pathname.slice('/proxies/'.length))

      if (rest.endsWith('/delay') && req.method === 'GET') {
        const name = rest.slice(0, -'/delay'.length)
        const delayRequest = {
          kind: 'proxy',
          name,
          url: url.searchParams.get('url') || '',
          timeout: url.searchParams.get('timeout') || '',
          query: Object.fromEntries(url.searchParams.entries()),
          status: null,
        }

        state.delayRequests.push(delayRequest)
        if (state.control.delayFailureStatus) {
          record.status = state.control.delayFailureStatus
          delayRequest.status = state.control.delayFailureStatus
          return json(res, { message: 'delay failure' }, state.control.delayFailureStatus)
        }
        const delay = Number(state.control.delayValue)

        if (state.proxies[name]) {
          state.proxies[name].history = [{ time: new Date().toISOString(), delay }]
        }
        record.status = 200
        delayRequest.status = 200
        delayRequest.delay = delay
        return json(res, { delay })
      }
      if (req.method === 'PUT') {
        const payload = await readBody(req)

        record.body = payload
        record.status = 200
        state.writes.push(record)
        if (state.proxies[rest] && typeof payload.name === 'string') {
          state.proxies[rest].now = payload.name
        }
        return json(res, {})
      }
    }
    if (
      url.pathname.startsWith('/group/') &&
      url.pathname.endsWith('/delay') &&
      req.method === 'GET'
    ) {
      const group = decodeURIComponent(url.pathname.slice('/group/'.length, -'/delay'.length))
      const delayRequest = {
        kind: 'group',
        name: group,
        url: url.searchParams.get('url') || '',
        timeout: url.searchParams.get('timeout') || '',
        query: Object.fromEntries(url.searchParams.entries()),
        status: null,
      }

      state.delayRequests.push(delayRequest)
      const proxy = state.proxies[group]

      if (!proxy) {
        record.status = 404
        delayRequest.status = 404
        return json(res, { message: 'group not found' }, 404)
      }
      const delay = Number(state.control.delayValue)
      const result = Object.fromEntries(
        (proxy.all ?? [])
          .filter((name) => state.proxies[name] && !state.proxies[name].all)
          .map((name) => [name, delay]),
      )

      for (const name of Object.keys(result)) {
        if (state.proxies[name]) {
          state.proxies[name].history = [{ time: new Date().toISOString(), delay }]
        }
      }
      record.status = 200
      delayRequest.status = 200
      delayRequest.result = result
      return json(res, result)
    }
    if (url.pathname === '/rules') {
      record.status = state.rulesStatus
      if (state.rulesStatus !== 200) {
        return json(res, { message: `rules unavailable: ${state.rulesStatus}` }, state.rulesStatus)
      }
      return json(res, { rules: state.rules })
    }
    if (url.pathname === '/providers/proxies') {
      record.status = 200
      return json(res, { providers: {} })
    }
    if (url.pathname === '/providers/rules') {
      record.status = 200
      return json(res, { providers: state.ruleProviders })
    }
    if (url.pathname === '/storage/zashboard') {
      record.status = 200
      return json(res, {})
    }
    if (url.pathname === '/stats') {
      record.status = 200
      return json(res, {})
    }
    if (url.pathname.startsWith('/connections/smart/')) {
      record.status = 200
      return json(res, {})
    }
    if (url.pathname.startsWith('/connections/') && req.method === 'DELETE') {
      const id = decodeURIComponent(url.pathname.slice('/connections/'.length))
      const closeRecord = { id, result: null, authorization: record.authorization }

      state.closeRequests.push(closeRecord)
      if (state.control.closeConnectionMode === 'failure') {
        record.status = state.control.closeFailureStatus
        closeRecord.result = 'failure'
        return json(res, { message: 'close failure' }, state.control.closeFailureStatus)
      }
      const index = state.connections.findIndex((item) => item.id === id)

      if (index < 0) {
        record.status = 404
        closeRecord.result = 'not_found'
        return json(res, { message: 'connection not found' }, 404)
      }
      const [closed] = state.connections.splice(index, 1)

      state.closedConnections.push(closed)
      closeRecord.result = 'closed'
      record.status = 200
      pushConnectionsSnapshot()
      return json(res, {})
    }
    if (url.pathname === '/connections' && req.method === 'DELETE') {
      const records = state.connections.map((connection) => ({
        id: connection.id,
        result: 'closed',
      }))

      state.closedConnections.push(...state.connections.splice(0))
      state.closeRequests.push(...records)
      record.status = 200
      pushConnectionsSnapshot()
      return json(res, {})
    }
    if (url.pathname.startsWith('/proxies/') && req.method === 'DELETE') {
      record.status = 200
      return json(res, {})
    }

    if (req.method === 'PUT' || req.method === 'POST' || req.method === 'PATCH') {
      const payload = await readBody(req)

      record.body = payload
      record.status = url.pathname === '/upgrade/ui' ? upgradeUIStatus : 200
      state.writes.push(record)
      if (record.status !== 200) return json(res, { message: 'UI upgrade failed' }, record.status)
      return json(res, {})
    }

    record.status = 200
    return json(res, {})
  })

  server.on('upgrade', (req, socket) => {
    const url = new URL(req.url, 'http://localhost')
    const type = url.pathname.replace(/^\//, '')

    sockets.add(socket)
    socket.on('close', () => {
      sockets.delete(socket)
      conn.open = false
      if (!conn.closedAt) conn.closedAt = Date.now()
    })
    socket.on('error', () => {
      sockets.delete(socket)
      conn.open = false
    })
    // 忽略客户端帧；M3 只验证下行推送、连接数与重连。
    socket.on('data', () => {})

    const accept = createHash('sha1')
      .update(req.headers['sec-websocket-key'] + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11')
      .digest('base64')
    const conn = {
      id: `ws-${nextWsId++}`,
      type,
      path: url.pathname,
      query: Object.fromEntries(url.searchParams.entries()),
      url: url.pathname + url.search,
      open: true,
      openedAt: Date.now(),
      closedAt: null,
      sentCount: 0,
      socket,
    }

    state.wsConnections.push(conn)
    socket.write(
      'HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n' +
        `Sec-WebSocket-Accept: ${accept}\r\n\r\n`,
    )

    if (type === 'connections') {
      // 初始快照同样通过一条下行帧发送。
      try {
        socket.write(encodeWsFrame(0x1, JSON.stringify(connectionsSnapshot())))
        conn.sentCount += 1
      } catch {
        conn.open = false
      }
    }
  })

  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve))
  const port = server.address().port
  const activeWsConnections = (type) =>
    state.wsConnections.filter((conn) => conn.open && (!type || conn.type === type)).length

  return {
    port,
    url: `http://127.0.0.1:${port}`,
    wsUrl: `ws://127.0.0.1:${port}`,
    state,
    activeWsConnections,
    pushTraffic,
    pushMemory,
    pushConnectionsSnapshot,
    pushLog,
    pushLogs,
    dropWs,
    close: () =>
      new Promise((resolve) => {
        for (const socket of sockets) socket.destroy()
        sockets.clear()
        for (const conn of state.wsConnections) conn.open = false
        server.closeAllConnections?.()
        server.close(resolve)
      }),
  }
}
