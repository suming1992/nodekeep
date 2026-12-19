import type { ProbeResult } from '@/helper/connectivity'
import type {
  Backend,
  BackendType,
  Connection,
  ConnectionRawMessage,
  DNSQuery,
  Log,
  Proxy,
} from '@/types'
import type { ShallowRef } from 'vue'
import type { UdpIdleTracker } from './udp-idle'

export interface Stream<T> {
  data: ShallowRef<T | undefined>
  close: () => void
}

export interface Subscription {
  close: () => void
}

export interface ProxiesPayload {
  proxies: Record<string, Proxy>
}

export interface ConnectionsPayload {
  reset?: boolean
  resetSpeed?: boolean
  connections: ConnectionRawMessage[]
  closed?: ConnectionRawMessage[]
  downloadTotal?: number
  uploadTotal?: number
}

export interface TrafficSample {
  available?: boolean
  down: number
  up: number
  downTotal?: number
  upTotal?: number
}

export interface MemorySample {
  inuse: number
}

export interface ConnectionsFilter {
  type?: 'tcp' | 'udp'
  src?: string
}

export interface ConnectionAccessor {
  chains(connection: Connection): string[]
  sampledSpeed?(connection: Connection): { download: number; upload: number }
  download(connection: Connection): number
  upload(connection: Connection): number
  start(connection: Connection): string | number
  rule(connection: Connection): string
  rulePayload(connection: Connection): string
  sourceIP(connection: Connection): string
  sourcePort(connection: Connection): string
  network(connection: Connection): string
  networkType(connection: Connection): string
  hostname(connection: Connection): string
  host(connection: Connection): string
  process(connection: Connection): string
  destination(connection: Connection): string
  inboundUser(connection: Connection): string
  sniffHost(connection: Connection): string
  remoteAddress(connection: Connection): string
  isDirect(connection: Connection): boolean
}

export interface VersionInfo {
  version: string
  apiVersion?: number
}

export interface SystemDriver {
  probe(
    backend: Backend,
    timeout: number,
    signal?: AbortSignal,
    authenticate?: boolean,
  ): Promise<ProbeResult>
  fetchVersion(): Promise<string | VersionInfo>
}

export interface MetricsDriver {
  traffic(): Stream<TrafficSample>
  memory(): Stream<MemorySample>
}

export interface ProxiesDriver {
  fetch(): Promise<ProxiesPayload>
  onChange?(refresh: () => void): Subscription
  select(group: string, name: string): Promise<void>
  clearFixed(group: string): Promise<void>
  testNode(name: string, url: string, timeout: number): Promise<number>
  testGroup(group: string, url: string, timeout: number): Promise<Record<string, number>>
}

export interface ConfigDriver {
  queryDNS(params: { name: string; type: string }): Promise<DNSQuery>
}

export interface LogsDriver {
  subscribe(level: string, onBatch: (logs: Log[], reset?: boolean) => void): Subscription
}

export interface ConnectionsDriver {
  accessor: ConnectionAccessor
  subscribe(idle?: UdpIdleTracker): Stream<ConnectionsPayload>
  disconnect(id: string): Promise<void>
  disconnectAll(filter?: ConnectionsFilter): Promise<void>
}

export interface Driver {
  type: BackendType
  reset?: () => void
  system: SystemDriver
  metrics: MetricsDriver
  proxies: ProxiesDriver
  config: ConfigDriver
  logs: LogsDriver
  connections: ConnectionsDriver
}
