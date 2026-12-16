/*
 * 隔离的本地 sing-box daemon.StartedService 模拟服务。
 *
 * 协议依据仓库内恢复的 v3.22.0 快照：
 *   vendor/sing-box/daemon/started_service.proto
 *   src/gen/daemon/started_service_pb.ts
 *
 * 同时支持：
 *   - gRPC-Web over HTTP（POST /daemon.StartedService/<Method>，二进制 protobuf）
 *   - grpc-websockets 子协议（WebSocket /daemon.StartedService/<Method>，下行二进制帧为 gRPC-Web 帧）
 *
 * 只监听 127.0.0.1，不访问任何真实服务。
 */
import { createHash } from 'node:crypto'
import { createServer } from 'node:http'

export const SERVICE_PATH = '/daemon.StartedService'

export const DEFAULT_SINGBOX_GROUPS = [
  {
    tag: 'Proxy',
    type: 'selector',
    selectable: true,
    selected: 'Node-A',
    isExpand: true,
    items: [
      { tag: 'Node-A', type: 'shadowsocks', urlTestTime: 0, urlTestDelay: 0 },
      { tag: 'Node-B', type: 'vmess', urlTestTime: 0, urlTestDelay: 0 },
    ],
  },
  {
    tag: 'Auto',
    type: 'urltest',
    selectable: false,
    selected: 'Node-A',
    isExpand: true,
    items: [
      { tag: 'Node-A', type: 'shadowsocks', urlTestTime: 0, urlTestDelay: 0 },
      { tag: 'Node-B', type: 'vmess', urlTestTime: 0, urlTestDelay: 0 },
    ],
  },
]

export const DEFAULT_SINGBOX_OUTBOUNDS = [
  { tag: 'Node-A', type: 'shadowsocks', urlTestTime: 1760000000, urlTestDelay: 55 },
  { tag: 'Node-B', type: 'vmess', urlTestTime: 1760000000, urlTestDelay: 142 },
  { tag: 'DIRECT', type: 'direct', urlTestTime: 0, urlTestDelay: 0 },
]

export const DEFAULT_SINGBOX_STATUS = {
  memory: 134217728,
  goroutines: 12,
  connectionsIn: 2,
  connectionsOut: 2,
  trafficAvailable: true,
  uplink: 1200,
  downlink: 3400,
  uplinkTotal: 13000,
  downlinkTotal: 27000,
}

export const DEFAULT_SINGBOX_CONNECTIONS = [
  {
    id: 'conn-1',
    inbound: 'mixed-in',
    inboundType: 'mixed',
    ipVersion: 4,
    network: 'tcp',
    source: '192.168.1.10:51000',
    destination: '93.184.216.34:443',
    domain: 'example.com',
    protocol: 'tls',
    user: '',
    fromOutbound: 'Proxy',
    createdAt: 1760000000,
    closedAt: 0,
    uplink: 0,
    downlink: 0,
    uplinkTotal: 10000,
    downlinkTotal: 20000,
    rule: 'domain_suffix:example.com',
    outbound: 'Node-A',
    outboundType: 'shadowsocks',
    chainList: ['Proxy', 'Node-A'],
    processInfo: {
      processId: 1234,
      userId: 0,
      userName: '',
      processPath: '/usr/bin/curl',
      packageNames: [],
    },
  },
  {
    id: 'conn-2',
    inbound: 'mixed-in',
    inboundType: 'mixed',
    ipVersion: 4,
    network: 'tcp',
    source: '192.168.1.10:51001',
    destination: '10.0.0.2:443',
    domain: 'api.test',
    protocol: 'http',
    user: '',
    fromOutbound: 'Proxy',
    createdAt: 1760000010,
    closedAt: 0,
    uplink: 0,
    downlink: 0,
    uplinkTotal: 3000,
    downlinkTotal: 7000,
    rule: 'domain:api.test',
    outbound: 'Node-B',
    outboundType: 'vmess',
    chainList: ['Proxy', 'Node-B'],
    processInfo: {
      processId: 2345,
      userId: 0,
      userName: '',
      processPath: '/usr/bin/wget',
      packageNames: [],
    },
  },
]

// ---------- 最小 protobuf 编解码（按 started_service.proto 字段号） ----------
const varint = (value) => {
  let v = typeof value === 'bigint' ? value : BigInt(value)

  if (v < 0n) v = BigInt.asUintN(64, v)

  const bytes = []

  do {
    let byte = Number(v & 0x7fn)

    v >>= 7n
    if (v > 0n) byte |= 0x80
    bytes.push(byte)
  } while (v > 0n)

  return Buffer.from(bytes)
}

const tag = (field, wire) => varint((field << 3) | wire)

const fieldString = (field, value) => {
  if (!value) return Buffer.alloc(0)
  const data = Buffer.from(String(value), 'utf8')

  return Buffer.concat([tag(field, 2), varint(data.length), data])
}

const fieldVarint = (field, value) => {
  if (value === 0 || value === 0n || value === null || value === undefined) return Buffer.alloc(0)

  return Buffer.concat([tag(field, 0), varint(value)])
}

const fieldBool = (field, value) =>
  value ? Buffer.concat([tag(field, 0), Buffer.from([1])]) : Buffer.alloc(0)

const fieldMessage = (field, data) => {
  if (!data || !data.length) return Buffer.alloc(0)
  return Buffer.concat([tag(field, 2), varint(data.length), data])
}

export const encodeVersion = ({ version = '', apiVersion = 0 } = {}) =>
  Buffer.concat([fieldString(1, version), fieldVarint(2, apiVersion)])

export const encodeGroupItem = (item = {}) =>
  Buffer.concat([
    fieldString(1, item.tag),
    fieldString(2, item.type),
    fieldVarint(3, item.urlTestTime),
    fieldVarint(4, item.urlTestDelay),
  ])

export const encodeGroup = (group = {}) =>
  Buffer.concat([
    fieldString(1, group.tag),
    fieldString(2, group.type),
    fieldBool(3, group.selectable),
    fieldString(4, group.selected),
    fieldBool(5, group.isExpand),
    ...(group.items ?? []).map((item) => fieldMessage(6, encodeGroupItem(item))),
  ])

export const encodeGroups = (groups = []) =>
  Buffer.concat(groups.map((group) => fieldMessage(1, encodeGroup(group))))

export const encodeOutboundList = (outbounds = []) =>
  Buffer.concat(outbounds.map((item) => fieldMessage(1, encodeGroupItem(item))))

export const encodeSelectOutboundRequest = ({ groupTag = '', outboundTag = '' } = {}) =>
  Buffer.concat([fieldString(1, groupTag), fieldString(2, outboundTag)])

export const encodeURLTestRequest = ({ outboundTag = '' } = {}) => fieldString(1, outboundTag)

export const encodeCloseConnectionRequest = ({ id = '' } = {}) => fieldString(1, id)

export const encodeStatus = (status = {}) =>
  Buffer.concat([
    fieldVarint(1, status.memory),
    fieldVarint(2, status.goroutines),
    fieldVarint(3, status.connectionsIn),
    fieldVarint(4, status.connectionsOut),
    fieldBool(5, status.trafficAvailable),
    fieldVarint(6, status.uplink),
    fieldVarint(7, status.downlink),
    fieldVarint(8, status.uplinkTotal),
    fieldVarint(9, status.downlinkTotal),
  ])

const encodeProcessInfo = (info = {}) =>
  Buffer.concat([
    fieldVarint(1, info.processId),
    fieldVarint(2, info.userId),
    fieldString(3, info.userName),
    fieldString(4, info.processPath),
    ...(info.packageNames ?? []).map((name) => fieldString(5, name)),
  ])

export const encodeConnection = (connection = {}) =>
  Buffer.concat([
    fieldString(1, connection.id),
    fieldString(2, connection.inbound),
    fieldString(3, connection.inboundType),
    fieldVarint(4, connection.ipVersion),
    fieldString(5, connection.network),
    fieldString(6, connection.source),
    fieldString(7, connection.destination),
    fieldString(8, connection.domain),
    fieldString(9, connection.protocol),
    fieldString(10, connection.user),
    fieldString(11, connection.fromOutbound),
    fieldVarint(12, connection.createdAt),
    fieldVarint(13, connection.closedAt),
    fieldVarint(14, connection.uplink),
    fieldVarint(15, connection.downlink),
    fieldVarint(16, connection.uplinkTotal),
    fieldVarint(17, connection.downlinkTotal),
    fieldString(18, connection.rule),
    fieldString(19, connection.outbound),
    fieldString(20, connection.outboundType),
    ...(connection.chainList ?? []).map((name) => fieldString(21, name)),
    fieldMessage(22, encodeProcessInfo(connection.processInfo)),
  ])

export const encodeConnectionEvent = (event = {}) =>
  Buffer.concat([
    fieldVarint(1, event.type),
    fieldString(2, event.id),
    fieldMessage(3, event.connection ? encodeConnection(event.connection) : Buffer.alloc(0)),
    fieldVarint(4, event.uplinkDelta),
    fieldVarint(5, event.downlinkDelta),
    fieldVarint(6, event.closedAt),
  ])

export const encodeConnectionEvents = ({ events = [], reset = false } = {}) =>
  Buffer.concat([
    ...events.map((event) => fieldMessage(1, encodeConnectionEvent(event))),
    fieldBool(2, reset),
  ])

export const encodeLogMessage = ({ level = 4, message = '' } = {}) =>
  Buffer.concat([fieldVarint(1, level), fieldString(2, message)])

export const encodeLog = ({ messages = [], reset = false } = {}) =>
  Buffer.concat([
    ...messages.map((message) => fieldMessage(1, encodeLogMessage(message))),
    fieldBool(2, reset),
  ])

export const encodeEmpty = () => Buffer.alloc(0)

export const encodeGrpcFrame = (flag, payload = Buffer.alloc(0)) => {
  const header = Buffer.alloc(5)

  header[0] = flag & 0xff
  header.writeUInt32BE(payload.length, 1)
  return Buffer.concat([header, payload])
}

export const encodeGrpcEnvelope = (payload = Buffer.alloc(0)) => encodeGrpcFrame(0, payload)

export const encodeTrailerFrame = (code = 0, message = '') => {
  let text = `grpc-status: ${code}\r\n`

  if (message) text += `grpc-message: ${encodeURIComponent(message)}\r\n`
  return encodeGrpcFrame(0x80, Buffer.from(text, 'utf8'))
}

const parseProtoFields = (buffer) => {
  const fields = []
  let offset = 0

  const readVarint = () => {
    let result = 0n
    let shift = 0n

    while (offset < buffer.length) {
      const byte = buffer[offset++]

      result |= BigInt(byte & 0x7f) << shift
      if ((byte & 0x80) === 0) return result
      shift += 7n
      if (shift > 63n) throw new Error('invalid varint')
    }
    throw new Error('truncated varint')
  }

  while (offset < buffer.length) {
    const key = Number(readVarint())
    const field = key >>> 3
    const wire = key & 0x07

    if (field === 0) throw new Error('invalid field 0')
    if (wire === 0) {
      fields.push({ field, wire, value: readVarint() })
    } else if (wire === 2) {
      const length = Number(readVarint())

      if (offset + length > buffer.length) throw new Error('truncated length-delimited field')
      const data = buffer.subarray(offset, offset + length)

      offset += length
      fields.push({ field, wire, value: data })
    } else if (wire === 1) {
      if (offset + 8 > buffer.length) throw new Error('truncated fixed64')
      fields.push({ field, wire, value: buffer.subarray(offset, offset + 8) })
      offset += 8
    } else if (wire === 5) {
      if (offset + 4 > buffer.length) throw new Error('truncated fixed32')
      fields.push({ field, wire, value: buffer.subarray(offset, offset + 4) })
      offset += 4
    } else {
      throw new Error(`unsupported wire type ${wire}`)
    }
  }

  return fields
}

const stringField = (fields, field) => {
  const found = fields.find((item) => item.field === field && item.wire === 2)
  return found ? found.value.toString('utf8') : ''
}

const varintField = (fields, field) => {
  const found = fields.find((item) => item.field === field && item.wire === 0)
  return found ? Number(found.value) : 0
}

const boolField = (fields, field) =>
  !!fields.find((item) => item.field === field && item.wire === 0 && item.value !== 0n)

export const decodeVersion = (buffer) => {
  const fields = parseProtoFields(buffer)
  return { version: stringField(fields, 1), apiVersion: varintField(fields, 2) }
}

export const decodeSelectOutboundRequest = (buffer) => {
  const fields = parseProtoFields(buffer)
  return { groupTag: stringField(fields, 1), outboundTag: stringField(fields, 2) }
}

const decodeGroupItem = (buffer) => {
  const fields = parseProtoFields(buffer)
  return {
    tag: stringField(fields, 1),
    type: stringField(fields, 2),
    urlTestTime: varintField(fields, 3),
    urlTestDelay: varintField(fields, 4),
  }
}

const decodeGroup = (buffer) => {
  const fields = parseProtoFields(buffer)
  return {
    tag: stringField(fields, 1),
    type: stringField(fields, 2),
    selectable: boolField(fields, 3),
    selected: stringField(fields, 4),
    isExpand: boolField(fields, 5),
    items: fields
      .filter((item) => item.field === 6 && item.wire === 2)
      .map((item) => decodeGroupItem(item.value)),
  }
}

export const decodeGroups = (buffer) => {
  const fields = parseProtoFields(buffer)
  return fields
    .filter((item) => item.field === 1 && item.wire === 2)
    .map((item) => decodeGroup(item.value))
}

export const decodeOutboundList = (buffer) => {
  const fields = parseProtoFields(buffer)
  return fields
    .filter((item) => item.field === 1 && item.wire === 2)
    .map((item) => decodeGroupItem(item.value))
}

export const decodeURLTestRequest = (buffer) => {
  const fields = parseProtoFields(buffer)
  return { outboundTag: stringField(fields, 1) }
}

export const decodeCloseConnectionRequest = (buffer) => {
  const fields = parseProtoFields(buffer)
  return { id: stringField(fields, 1) }
}

export const decodeStatus = (buffer) => {
  const fields = parseProtoFields(buffer)
  return {
    memory: varintField(fields, 1),
    goroutines: varintField(fields, 2),
    connectionsIn: varintField(fields, 3),
    connectionsOut: varintField(fields, 4),
    trafficAvailable: boolField(fields, 5),
    uplink: varintField(fields, 6),
    downlink: varintField(fields, 7),
    uplinkTotal: varintField(fields, 8),
    downlinkTotal: varintField(fields, 9),
  }
}

const decodeProcessInfo = (buffer) => {
  if (!buffer) return null
  const fields = parseProtoFields(buffer)
  return {
    processId: varintField(fields, 1),
    userId: varintField(fields, 2),
    userName: stringField(fields, 3),
    processPath: stringField(fields, 4),
    packageNames: fields
      .filter((item) => item.field === 5 && item.wire === 2)
      .map((item) => item.value.toString('utf8')),
  }
}

export const decodeConnection = (buffer) => {
  const fields = parseProtoFields(buffer)
  const process = fields.find((item) => item.field === 22 && item.wire === 2)
  return {
    id: stringField(fields, 1),
    inbound: stringField(fields, 2),
    inboundType: stringField(fields, 3),
    ipVersion: varintField(fields, 4),
    network: stringField(fields, 5),
    source: stringField(fields, 6),
    destination: stringField(fields, 7),
    domain: stringField(fields, 8),
    protocol: stringField(fields, 9),
    user: stringField(fields, 10),
    fromOutbound: stringField(fields, 11),
    createdAt: varintField(fields, 12),
    closedAt: varintField(fields, 13),
    uplink: varintField(fields, 14),
    downlink: varintField(fields, 15),
    uplinkTotal: varintField(fields, 16),
    downlinkTotal: varintField(fields, 17),
    rule: stringField(fields, 18),
    outbound: stringField(fields, 19),
    outboundType: stringField(fields, 20),
    chainList: fields
      .filter((item) => item.field === 21 && item.wire === 2)
      .map((item) => item.value.toString('utf8')),
    processInfo: decodeProcessInfo(process?.value),
  }
}

export const decodeConnectionEvents = (buffer) => {
  const fields = parseProtoFields(buffer)
  return {
    events: fields
      .filter((item) => item.field === 1 && item.wire === 2)
      .map((item) => {
        const eventFields = parseProtoFields(item.value)
        const connection = eventFields.find((field) => field.field === 3 && field.wire === 2)
        return {
          type: varintField(eventFields, 1),
          id: stringField(eventFields, 2),
          connection: connection ? decodeConnection(connection.value) : null,
          uplinkDelta: varintField(eventFields, 4),
          downlinkDelta: varintField(eventFields, 5),
          closedAt: varintField(eventFields, 6),
        }
      }),
    reset: boolField(fields, 2),
  }
}

export const decodeLog = (buffer) => {
  const fields = parseProtoFields(buffer)
  return {
    messages: fields
      .filter((item) => item.field === 1 && item.wire === 2)
      .map((item) => {
        const messageFields = parseProtoFields(item.value)
        return {
          level: varintField(messageFields, 1),
          message: stringField(messageFields, 2),
        }
      }),
    reset: boolField(fields, 2),
  }
}

export const decodeGrpcWebBody = (buffer) => {
  const frames = []
  let offset = 0

  while (offset + 5 <= buffer.length) {
    const flag = buffer[offset]
    const length = buffer.readUInt32BE(offset + 1)

    if (offset + 5 + length > buffer.length) break
    frames.push({
      flag,
      payload: buffer.subarray(offset + 5, offset + 5 + length),
    })
    offset += 5 + length
  }

  const messages = frames.filter((frame) => (frame.flag & 0x80) === 0).map((frame) => frame.payload)
  const trailerFrame = frames.find((frame) => (frame.flag & 0x80) !== 0)
  const trailer = {}

  if (trailerFrame) {
    for (const line of trailerFrame.payload.toString('utf8').split('\r\n')) {
      const index = line.indexOf(':')

      if (index > 0) {
        const key = line.slice(0, index).trim().toLowerCase()
        const value = line.slice(index + 1).trim()

        trailer[key] = key === 'grpc-message' ? safeDecode(value) : value
      }
    }
  }

  return { frames, messages, trailer, truncated: offset !== buffer.length }
}

const safeDecode = (value) => {
  try {
    return decodeURIComponent(value)
  } catch {
    return value
  }
}

// ---------- 模拟服务 ----------
const CORS = {
  'access-control-allow-origin': '*',
  'access-control-allow-headers': '*',
  'access-control-allow-methods': 'POST, GET, OPTIONS',
  'access-control-expose-headers':
    'grpc-status, grpc-message, grpc-status-details-bin, content-type, content-encoding, grpc-encoding, grpc-accept-encoding',
  'access-control-max-age': '600',
}

const clone = (value) => structuredClone(value)

const readRequestBody = (req) =>
  new Promise((resolve, reject) => {
    const chunks = []

    req.on('data', (chunk) => chunks.push(chunk))
    req.on('end', () => resolve(Buffer.concat(chunks)))
    req.on('error', reject)
  })

const firstGrpcEnvelopePayload = (body) => {
  if (!body || body.length < 5) return Buffer.alloc(0)
  const length = body.readUInt32BE(1)

  if (body.length < 5 + length) return Buffer.alloc(0)
  return body.subarray(5, 5 + length)
}

class WsPeer {
  constructor(socket) {
    this.socket = socket
    this.buffer = Buffer.alloc(0)
    this.closed = false
    this.onMessage = () => {}
    this.onClose = () => {}
    socket.on('data', (chunk) => this.feed(chunk))
    socket.on('close', () => this.handleClose())
    socket.on('error', () => this.handleClose())
  }

  handleClose() {
    if (this.closed) return
    this.closed = true
    this.onClose()
  }

  feed(chunk) {
    this.buffer = Buffer.concat([this.buffer, chunk])

    for (;;) {
      if (this.buffer.length < 2) return
      const first = this.buffer[0]
      const second = this.buffer[1]
      const opcode = first & 0x0f
      const masked = (second & 0x80) !== 0
      let length = second & 0x7f
      let offset = 2

      if (length === 126) {
        if (this.buffer.length < offset + 2) return
        length = this.buffer.readUInt16BE(offset)
        offset += 2
      } else if (length === 127) {
        if (this.buffer.length < offset + 8) return
        length = Number(this.buffer.readBigUInt64BE(offset))
        offset += 8
      }

      let mask

      if (masked) {
        if (this.buffer.length < offset + 4) return
        mask = this.buffer.subarray(offset, offset + 4)
        offset += 4
      }

      if (this.buffer.length < offset + length) return
      let payload = Buffer.from(this.buffer.subarray(offset, offset + length))

      this.buffer = this.buffer.subarray(offset + length)

      if (masked) {
        for (let i = 0; i < payload.length; i++) payload[i] ^= mask[i % 4]
      }

      if (opcode === 0x8) {
        this.sendFrame(0x8, Buffer.alloc(0))
        this.socket.end()
        this.handleClose()
        return
      }
      if (opcode === 0x9) {
        this.sendFrame(0xa, payload)
        continue
      }
      if (opcode === 0xa) continue
      if (opcode === 0x0 || opcode === 0x1 || opcode === 0x2) this.onMessage(opcode, payload)
    }
  }

  sendFrame(opcode, payload = Buffer.alloc(0)) {
    if (this.closed || this.socket.destroyed) return
    const length = payload.length
    let header

    if (length < 126) {
      header = Buffer.from([0x80 | opcode, length])
    } else if (length < 65536) {
      header = Buffer.alloc(4)
      header[0] = 0x80 | opcode
      header[1] = 126
      header.writeUInt16BE(length, 2)
    } else {
      header = Buffer.alloc(10)
      header[0] = 0x80 | opcode
      header[1] = 127
      header.writeBigUInt64BE(BigInt(length), 2)
    }
    try {
      this.socket.write(Buffer.concat([header, payload]))
    } catch {
      this.handleClose()
    }
  }

  sendBinary(payload) {
    this.sendFrame(0x2, payload)
  }

  close() {
    if (this.closed) return
    this.sendFrame(0x8, Buffer.alloc(0))
    this.socket.end()
    this.handleClose()
  }
}

const parseWsHeaders = (text) => {
  const headers = {}

  for (const line of text.split('\r\n')) {
    const index = line.indexOf(':')

    if (index > 0) {
      headers[line.slice(0, index).trim().toLowerCase()] = line.slice(index + 1).trim()
    }
  }
  return headers
}

const parseClientWsFrames = (data) => {
  const frames = []
  let offset = 0

  while (offset < data.length) {
    const rest = data.length - offset

    if (rest === 1 && data[offset] === 1) {
      frames.push({ kind: 'finish' })
      offset += 1
      continue
    }

    if (rest >= 6 && data[offset] === 0) {
      const flag = data[offset + 1]
      const length = data.readUInt32BE(offset + 2)

      if (offset + 6 + length <= data.length) {
        frames.push({
          kind: 'message',
          flag,
          payload: data.subarray(offset + 6, offset + 6 + length),
        })
        offset += 6 + length
        continue
      }
    }

    if (rest >= 5) {
      const flag = data[offset]
      const length = data.readUInt32BE(offset + 1)

      if (offset + 5 + length <= data.length) {
        frames.push({
          kind: 'message',
          flag,
          payload: data.subarray(offset + 5, offset + 5 + length),
        })
        offset += 5 + length
        continue
      }
    }

    frames.push({ kind: 'unknown', payload: data.subarray(offset) })
    break
  }

  return frames
}

export const createSingboxMockServer = async ({
  version = { version: '1.12.0', apiVersion: 1 },
  groups = DEFAULT_SINGBOX_GROUPS,
  outbounds = DEFAULT_SINGBOX_OUTBOUNDS,
  status = DEFAULT_SINGBOX_STATUS,
  connections = DEFAULT_SINGBOX_CONNECTIONS,
  authToken = null,
  delayMs = 0,
  selectMode = 'confirm',
  urlTestMode = 'confirm',
  urlTestDelay = 321,
  closeConnectionMode = 'confirm',
} = {}) => {
  const state = {
    version: clone(version),
    groups: clone(groups),
    outbounds: clone(outbounds),
    status: { ...DEFAULT_SINGBOX_STATUS, ...clone(status) },
    connections: clone(connections),
    closedConnections: [],
    requests: [],
    getVersionRequests: [],
    selectRequests: [],
    urlTestRequests: [],
    closeRequests: [],
    wsConnections: [],
    subscriptions: new Map(),
    subscriptionOpens: {},
    pushCounts: {
      SubscribeGroups: 0,
      SubscribeOutbounds: 0,
      SubscribeStatus: 0,
      SubscribeConnections: 0,
      SubscribeLog: 0,
    },
    initialSends: {
      SubscribeGroups: 0,
      SubscribeOutbounds: 0,
      SubscribeStatus: 0,
      SubscribeConnections: 0,
    },
    control: {
      authToken,
      delayMs,
      selectMode,
      selectErrorCode: 9,
      selectErrorMessage: 'select outbound failed',
      urlTestMode,
      urlTestDelay,
      urlTestTimestamp: null,
      closeConnectionMode,
      closeErrorCode: 9,
      closeErrorMessage: 'close connection failed',
    },
  }

  let nextId = 1
  const sockets = new Set()
  const timers = new Set()

  const activeSubscriptions = (method) =>
    [...state.subscriptions.values()].filter((sub) => sub.open && sub.method === method).length

  const subscriptionTotal = (method) =>
    [...state.subscriptions.values()].filter((sub) => sub.method === method).length

  const isAuthorized = (authorization) =>
    state.control.authToken === null || authorization === `Bearer ${state.control.authToken}`

  const writeGrpcError = (res, code, message) => {
    res.writeHead(200, {
      ...CORS,
      'content-type': 'application/grpc-web+proto',
      'x-grpc-web': '1',
      'cache-control': 'no-store',
      'grpc-status': String(code),
      'grpc-message': encodeURIComponent(message),
    })
    res.end()
  }

  const writeUnary = (res, payload) => {
    const body = Buffer.concat([encodeGrpcEnvelope(payload), encodeTrailerFrame(0)])

    res.writeHead(200, {
      ...CORS,
      'content-type': 'application/grpc-web+proto',
      'x-grpc-web': '1',
      'cache-control': 'no-store',
      'content-length': String(body.length),
    })
    res.end(body)
  }

  const waitDelay = (req, res, ms) =>
    new Promise((resolve) => {
      if (ms <= 0) {
        resolve(true)
        return
      }

      let settled = false
      const done = (ok) => {
        if (settled) return
        settled = true
        clearTimeout(timer)
        timers.delete(timer)
        req.off('aborted', onAborted)
        res.off('close', onClose)
        resolve(ok)
      }
      const onAborted = () => done(false)
      const onClose = () => {
        if (!res.writableEnded) done(false)
      }
      const timer = setTimeout(() => done(!res.destroyed && !res.writableEnded), ms)

      timers.add(timer)
      req.once('aborted', onAborted)
      res.once('close', onClose)
    })

  const broadcast = (method, payload) => {
    const frame = encodeGrpcFrame(0, payload)

    for (const sub of state.subscriptions.values()) {
      if (!sub.open || sub.method !== method) continue
      try {
        sub.sendFrame(frame)
      } catch {
        sub.close()
      }
    }
  }

  const pushGroups = () => {
    state.pushCounts.SubscribeGroups += 1
    broadcast('SubscribeGroups', encodeGroups(state.groups))
  }

  const pushOutbounds = () => {
    state.pushCounts.SubscribeOutbounds += 1
    broadcast('SubscribeOutbounds', encodeOutboundList(state.outbounds))
  }

  const pushStatus = (next = {}) => {
    state.status = { ...state.status, ...next }
    state.pushCounts.SubscribeStatus += 1
    broadcast('SubscribeStatus', encodeStatus(state.status))
    return { ...state.status }
  }

  const pushLogs = ({ messages = [], reset = false } = {}) => {
    state.pushCounts.SubscribeLog += 1
    broadcast('SubscribeLog', encodeLog({ messages, reset }))
  }

  const currentStatus = () => ({ ...state.status })

  const applyConnectionEvents = (events, reset) => {
    if (reset) state.connections = []

    for (const event of events) {
      const id = event.id || event.connection?.id || ''
      const existing = state.connections.find((item) => item.id === id)

      if (event.type === 0 && event.connection) {
        if (!existing) state.connections.push(clone(event.connection))
        else Object.assign(existing, clone(event.connection))
      } else if (event.type === 1) {
        if (existing) {
          if (event.connection) Object.assign(existing, clone(event.connection))
          if (event.uplinkDelta) existing.uplinkTotal += event.uplinkDelta
          if (event.downlinkDelta) existing.downlinkTotal += event.downlinkDelta
          if (event.closedAt) existing.closedAt = event.closedAt
        }
      } else if (event.type === 2) {
        const index = state.connections.findIndex((item) => item.id === id)
        const final =
          event.connection ??
          (index >= 0
            ? {
                ...state.connections[index],
                closedAt:
                  event.closedAt ||
                  state.connections[index].closedAt ||
                  Math.floor(Date.now() / 1000),
              }
            : null)

        if (index >= 0) state.connections.splice(index, 1)
        if (final && !state.closedConnections.some((item) => item.id === final.id)) {
          state.closedConnections.push(clone(final))
        }
      }
    }
  }

  const pushConnectionEvents = (events = [], { reset = false, updateState = true } = {}) => {
    const normalized = events.map((event) => ({ ...event }))

    if (updateState) applyConnectionEvents(normalized, reset)
    state.pushCounts.SubscribeConnections += 1
    broadcast('SubscribeConnections', encodeConnectionEvents({ events: normalized, reset }))
  }

  const resetConnections = () => {
    state.connections = []
    state.closedConnections = []
    pushConnectionEvents([], { reset: true, updateState: false })
  }

  const pushConnectionNew = (connection) => {
    const normalized = clone(connection)

    if (!state.connections.some((item) => item.id === normalized.id)) {
      state.connections.push(normalized)
    }
    pushConnectionEvents([{ type: 0, id: normalized.id, connection: normalized }], {
      reset: false,
      updateState: false,
    })
  }

  const pushConnectionDelta = (id, { uplinkDelta = 0, downlinkDelta = 0 } = {}) => {
    const existing = state.connections.find((item) => item.id === id)

    if (existing) {
      existing.uplinkTotal += uplinkDelta
      existing.downlinkTotal += downlinkDelta
    }
    pushConnectionEvents([{ type: 1, id, uplinkDelta, downlinkDelta }], {
      reset: false,
      updateState: false,
    })
  }

  const pushConnectionClosed = (id) => {
    const index = state.connections.findIndex((item) => item.id === id)

    if (index < 0) return null

    const closedAt = Math.floor(Date.now() / 1000)
    const final = { ...state.connections[index], closedAt }

    state.connections.splice(index, 1)
    if (!state.closedConnections.some((item) => item.id === id)) {
      state.closedConnections.push(final)
    }
    pushConnectionEvents([{ type: 2, id, connection: final, closedAt }], {
      reset: false,
      updateState: false,
    })
    return final
  }

  const sendInitialStream = (method, sendFrame) => {
    if (method === 'SubscribeGroups') {
      sendFrame(encodeGrpcFrame(0, encodeGroups(state.groups)))
      state.initialSends.SubscribeGroups += 1
    } else if (method === 'SubscribeOutbounds') {
      sendFrame(encodeGrpcFrame(0, encodeOutboundList(state.outbounds)))
      state.initialSends.SubscribeOutbounds += 1
    } else if (method === 'SubscribeStatus') {
      sendFrame(encodeGrpcFrame(0, encodeStatus(state.status)))
      state.initialSends.SubscribeStatus += 1
    } else if (method === 'SubscribeConnections') {
      const events = state.connections.map((connection) => ({
        type: 0,
        id: connection.id,
        connection,
      }))

      sendFrame(encodeGrpcFrame(0, encodeConnectionEvents({ events, reset: false })))
      state.initialSends.SubscribeConnections += 1
    }
  }

  const handleURLTest = (request, res, requestRecord) => {
    const outboundTag = request.outboundTag
    const record = {
      outboundTag,
      authorization: requestRecord.authorization,
      at: Date.now(),
    }

    state.urlTestRequests.push(record)

    if (!outboundTag) {
      record.result = 'missing_tag'
      return writeGrpcError(res, 3, 'outboundTag is required')
    }
    if (state.control.urlTestMode === 'failure') {
      record.result = 'failure'
      return writeGrpcError(res, 9, 'url test failed')
    }

    // 未确认时只应答 unary，后续快照（包括重连首帧）仍保留旧值。
    const items = [...state.outbounds, ...state.groups.flatMap((group) => group.items)]
    const nodes = items.filter((item) => item.tag === outboundTag)
    const targets = nodes.length
      ? nodes
      : state.groups.find((group) => group.tag === outboundTag)?.items
    if (!targets) {
      record.result = 'not_found'
      return writeGrpcError(res, 5, `outbound not found: ${outboundTag}`)
    }
    if (state.control.urlTestMode === 'unconfirmed') {
      record.result = 'unconfirmed'
      return writeUnary(res, encodeEmpty())
    }

    const existingTimes = items.map((item) => Number(item.urlTestTime))
    const lastTimestamp = Number(state.lastUrlTestTimestamp ?? 0)
    const nextTimestamp =
      Math.max(0, ...existingTimes, lastTimestamp, Math.floor(Date.now() / 1000)) + 1
    const delay = Number(state.control.urlTestDelay)

    for (const item of targets) {
      item.urlTestTime = nextTimestamp
      item.urlTestDelay = delay
    }

    state.lastUrlTestTimestamp = nextTimestamp
    record.result = 'confirmed'
    record.urlTestTime = nextTimestamp
    record.urlTestDelay = delay

    pushGroups()
    pushOutbounds()

    return writeUnary(res, encodeEmpty())
  }

  const handleCloseConnection = (request, res, requestRecord) => {
    const record = {
      id: request.id,
      authorization: requestRecord.authorization,
      at: Date.now(),
    }

    state.closeRequests.push(record)

    if (state.control.closeConnectionMode === 'failure') {
      record.result = 'failure'
      return writeGrpcError(res, state.control.closeErrorCode, state.control.closeErrorMessage)
    }

    const closed = pushConnectionClosed(request.id)

    if (!closed) {
      record.result = 'not_found'
      return writeGrpcError(res, 5, `connection not found: ${request.id}`)
    }

    record.result = 'closed'
    return writeUnary(res, encodeEmpty())
  }

  const handleCloseAllConnections = (res) => {
    const ids = state.connections.map((item) => item.id)

    for (const id of ids) pushConnectionClosed(id)
    return writeUnary(res, encodeEmpty())
  }

  const addSubscription = (method, transport, sendFrame, close) => {
    const id = `sub-${nextId++}`
    const sub = {
      id,
      method,
      transport,
      open: true,
      openedAt: Date.now(),
      sendFrame,
      close: () => {
        if (!sub.open) return
        sub.open = false
        try {
          close()
        } catch {}
      },
    }

    state.subscriptions.set(id, sub)
    state.subscriptionOpens[method] = (state.subscriptionOpens[method] ?? 0) + 1
    return sub
  }

  const startHttpStream = (res, method) => {
    res.writeHead(200, {
      ...CORS,
      'content-type': 'application/grpc-web+proto',
      'x-grpc-web': '1',
      'cache-control': 'no-store',
    })
    res.flushHeaders?.()
    const sub = addSubscription(
      method,
      'http',
      (frame) => {
        if (!res.destroyed && !res.writableEnded) res.write(frame)
      },
      () => res.end(),
    )

    sendInitialStream(method, (frame) => res.write(frame))
    res.once('close', () => sub.close())
  }

  const handleSelectOutbound = (request, res, requestRecord) => {
    const { groupTag, outboundTag } = request
    const group = state.groups.find((item) => item.tag === groupTag)
    const record = {
      groupTag,
      outboundTag,
      authorization: requestRecord.authorization,
      at: Date.now(),
    }

    state.selectRequests.push(record)

    if (!group) {
      record.result = 'not_found'
      return writeGrpcError(res, 5, `group not found: ${groupTag}`)
    }
    if (!group.selectable) {
      record.result = 'not_selectable'
      return writeGrpcError(res, 9, `group is not selectable: ${groupTag}`)
    }
    if (!group.items.some((item) => item.tag === outboundTag)) {
      record.result = 'outbound_not_in_group'
      return writeGrpcError(res, 3, `outbound not in group: ${outboundTag}`)
    }

    const mode = state.control.selectMode

    if (mode === 'failure') {
      record.result = 'failure'
      return writeGrpcError(res, state.control.selectErrorCode, state.control.selectErrorMessage)
    }
    if (mode === 'unconfirmed') {
      record.result = 'unconfirmed'
      return writeUnary(res, encodeEmpty())
    }

    group.selected = outboundTag
    record.result = 'confirmed'
    pushGroups()
    return writeUnary(res, encodeEmpty())
  }

  const handleHttp = async (req, res) => {
    const url = new URL(req.url, 'http://localhost')

    if (req.method === 'OPTIONS') {
      res.writeHead(204, CORS)
      res.end()
      return
    }

    const path = url.pathname
    const authorization = req.headers.authorization || ''
    const requestRecord = {
      kind: 'http',
      method: req.method,
      path,
      search: url.search,
      authorization,
      status: null,
    }

    state.requests.push(requestRecord)

    if (!path.startsWith(`${SERVICE_PATH}/`)) {
      requestRecord.status = 404
      res.writeHead(404, { ...CORS, 'content-type': 'application/json' })
      res.end(JSON.stringify({ message: 'not found' }))
      return
    }

    const method = decodeURIComponent(path.slice(SERVICE_PATH.length + 1))
    const body = await readRequestBody(req)

    requestRecord.grpcMethod = method

    if (method === 'GetVersion') {
      state.getVersionRequests.push(requestRecord)
    }

    if (!isAuthorized(authorization)) {
      requestRecord.status = 16
      requestRecord.authError = true
      writeGrpcError(res, 16, 'Unauthenticated')
      return
    }

    if (method === 'GetVersion') {
      if (state.control.delayMs > 0) {
        const completed = await waitDelay(req, res, state.control.delayMs)

        if (!completed) {
          requestRecord.aborted = true
          requestRecord.status = 'aborted'
          return
        }
      }
      requestRecord.status = 0
      writeUnary(res, encodeVersion(state.version))
      return
    }

    if (
      method === 'SubscribeGroups' ||
      method === 'SubscribeOutbounds' ||
      method === 'SubscribeStatus' ||
      method === 'SubscribeConnections' ||
      method === 'SubscribeLog'
    ) {
      requestRecord.status = 0
      startHttpStream(res, method)
      return
    }

    if (method === 'SelectOutbound') {
      const request = decodeSelectOutboundRequest(firstGrpcEnvelopePayload(body))

      requestRecord.status = 0
      handleSelectOutbound(request, res, requestRecord)
      return
    }

    if (method === 'URLTest') {
      const request = decodeURLTestRequest(firstGrpcEnvelopePayload(body))

      requestRecord.status = 0
      handleURLTest(request, res, requestRecord)
      return
    }

    if (method === 'CloseConnection') {
      const request = decodeCloseConnectionRequest(firstGrpcEnvelopePayload(body))

      requestRecord.status = 0
      handleCloseConnection(request, res, requestRecord)
      return
    }

    if (method === 'CloseAllConnections') {
      requestRecord.status = 0
      handleCloseAllConnections(res)
      return
    }

    if (method === 'GetClashModeStatus') {
      requestRecord.status = 0
      writeUnary(res, Buffer.alloc(0))
      return
    }

    if (method === 'GetStartedAt') {
      requestRecord.status = 0
      writeUnary(res, fieldVarint(1, BigInt(Math.floor(Date.now() / 1000))))
      return
    }

    if (method === 'GetDefaultLogLevel') {
      requestRecord.status = 0
      writeUnary(res, fieldVarint(1, 4))
      return
    }

    if (method === 'ClearLogs' || method === 'SetClashMode' || method === 'SetGroupExpand') {
      requestRecord.status = 0
      writeUnary(res, encodeEmpty())
      return
    }

    if (method === 'GetDeprecatedWarnings') {
      requestRecord.status = 0
      writeUnary(res, encodeEmpty())
      return
    }

    requestRecord.status = 12
    writeGrpcError(res, 12, `unimplemented method: ${method}`)
  }

  const server = createServer((req, res) => {
    handleHttp(req, res).catch((error) => {
      state.requests.push({
        kind: 'http-error',
        method: req.method,
        path: req.url,
        status: 500,
        message: error instanceof Error ? error.message : String(error),
      })
      if (!res.headersSent) {
        res.writeHead(500, { ...CORS, 'content-type': 'application/json' })
      }
      res.end()
    })
  })

  server.on('upgrade', (req, socket) => {
    const url = new URL(req.url, 'http://localhost')
    const path = url.pathname

    if (!path.startsWith(`${SERVICE_PATH}/`)) {
      socket.destroy()
      return
    }

    const key = req.headers['sec-websocket-key']
    const offered = String(req.headers['sec-websocket-protocol'] ?? '')
      .split(',')
      .map((value) => value.trim())
      .filter(Boolean)

    if (!key) {
      socket.destroy()
      return
    }

    const protocol = offered.includes('grpc-websockets') ? 'grpc-websockets' : offered[0] || ''
    const accept = createHash('sha1')
      .update(key + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11')
      .digest('base64')
    const responseHeaders = [
      'HTTP/1.1 101 Switching Protocols',
      'Upgrade: websocket',
      'Connection: Upgrade',
      `Sec-WebSocket-Accept: ${accept}`,
    ]

    if (protocol) responseHeaders.push(`Sec-WebSocket-Protocol: ${protocol}`)
    socket.write(responseHeaders.join('\r\n') + '\r\n\r\n')
    sockets.add(socket)

    const method = decodeURIComponent(path.slice(SERVICE_PATH.length + 1))
    const connection = {
      id: `ws-${nextId++}`,
      method,
      transport: 'websocket',
      protocol,
      authorization: '',
      status: 'open',
      openedAt: Date.now(),
    }

    state.wsConnections.push(connection)

    const peer = new WsPeer(socket)
    let headerParsed = false
    let gotRequest = false
    let streamStarted = false
    let subscription = null

    peer.onClose = () => {
      sockets.delete(socket)
      connection.status = connection.authError ? 'auth_failed' : 'closed'
      connection.closedAt = Date.now()
      if (subscription) subscription.close()
    }

    const startStream = () => {
      if (streamStarted || !headerParsed || !gotRequest || connection.authError) return
      streamStarted = true

      if (
        method !== 'SubscribeGroups' &&
        method !== 'SubscribeOutbounds' &&
        method !== 'SubscribeStatus' &&
        method !== 'SubscribeConnections' &&
        method !== 'SubscribeLog'
      ) {
        connection.status = 'closed_unsupported'
        peer.close()
        return
      }

      subscription = addSubscription(
        method,
        'websocket',
        (frame) => peer.sendBinary(frame),
        () => peer.close(),
      )

      sendInitialStream(method, (frame) => peer.sendBinary(frame))
    }

    const applyHeaders = (payload) => {
      const headers = parseWsHeaders(payload.toString('utf8'))

      connection.authorization = headers.authorization || ''
      headerParsed = true

      if (!isAuthorized(connection.authorization)) {
        connection.authError = true
        connection.status = 'auth_failed'
        peer.sendBinary(encodeTrailerFrame(16, 'Unauthenticated'))
        setTimeout(() => peer.close(), 30)
        return
      }

      startStream()
    }

    peer.onMessage = (opcode, payload) => {
      if (opcode === 0x1) {
        applyHeaders(payload)
        return
      }

      if (opcode === 0x2) {
        if (connection.authError) return
        if (!headerParsed) {
          const text = payload.toString('utf8')

          if (/(?:^|\r\n)(?:content-type|x-grpc-web|authorization):/i.test(text)) {
            applyHeaders(payload)
            return
          }
        }
        const frames = parseClientWsFrames(payload)

        for (const frame of frames) {
          if (frame.kind === 'finish' || frame.kind === 'message') gotRequest = true
        }
        startStream()
      }
    }
  })

  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve))
  const port = server.address().port

  const setSelected = (groupTag, outboundTag) => {
    const group = state.groups.find((item) => item.tag === groupTag)

    if (!group) throw new Error(`unknown mock group: ${groupTag}`)
    group.selected = outboundTag
  }

  const setGroups = (nextGroups) => {
    state.groups = clone(nextGroups)
    pushGroups()
  }

  const setOutbounds = (nextOutbounds) => {
    state.outbounds = clone(nextOutbounds)
    pushOutbounds()
  }

  const dropSubscriptions = (method) => {
    let dropped = 0

    for (const sub of [...state.subscriptions.values()]) {
      if (!sub.open) continue
      if (method && sub.method !== method) continue
      sub.close()
      dropped += 1
    }
    return dropped
  }

  return {
    port,
    url: `http://127.0.0.1:${port}`,
    wsUrl: `ws://127.0.0.1:${port}`,
    state,
    activeSubscriptions,
    subscriptionTotal,
    pushGroups,
    pushOutbounds,
    pushStatus,
    currentStatus,
    pushLogs,
    pushConnectionEvents,
    resetConnections,
    pushConnectionDelta,
    pushConnectionNew,
    pushConnectionClosed,
    dropSubscriptions,
    setSelected,
    setGroups,
    setOutbounds,
    async close() {
      for (const timer of timers) clearTimeout(timer)
      timers.clear()
      for (const sub of state.subscriptions.values()) sub.open = false
      state.subscriptions.clear()
      for (const socket of sockets) socket.destroy()
      sockets.clear()
      server.closeAllConnections?.()
      await new Promise((resolve) => server.close(resolve))
    },
  }
}
