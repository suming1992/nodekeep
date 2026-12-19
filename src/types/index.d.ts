import type { Connection as SingboxConnection } from '@/gen/daemon/started_service_pb'

export type BackendType = 'singbox'

export type Backend = {
  type: BackendType
  protocol: string
  host: string
  port: string
  secondaryPath: string
  password: string
  uuid: string
  label?: string
}

export type History = {
  time: string
  delay: number
}[]

export type Proxy = {
  id?: string
  name: string
  type: string
  history: History
  extra: Record<
    string,
    {
      alive: boolean
      history: History
    }
  >
  all?: string[]
  udp?: boolean
  xudp?: boolean
  now: string
  fixed?: string
  icon: string
  hidden?: boolean
  selectable?: boolean
  testUrl?: string
  'dialer-proxy'?: string
}

export type ConnectionRawMessage = SingboxConnection

export type Connection = ConnectionRawMessage & {
  downloadSpeed: number
  uploadSpeed: number
}

export type Log = {
  type: LOG_LEVEL
  payload: string
}

export type LogWithSeq = Log & { seq: number; time: string }

export type DNSQuery = {
  AD: boolean
  CD: boolean
  RA: boolean
  RD: boolean
  TC: boolean
  status: number
  Question: {
    Name: string
    Qtype: number
    Qclass: number
  }[]
  Answer?: {
    TTL: number
    data: string
    name: string
    type: number
  }[]
}

export type SourceIPLabel = {
  key: string
  label: string
  id: string
  scope?: string[]
}
