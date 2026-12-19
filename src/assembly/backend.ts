import { activeBackend } from '@/store/setup'
import { ref } from 'vue'

export enum Core {
  Singbox = 'singbox',
  Unknown = 'unknown',
}

export const core = ref<Core>(Core.Unknown)

export const resetCore = () => {
  core.value = Core.Unknown
}

export type Cap =
  | 'dashboardUpgrade'
  | 'dashboardUpdateCheck'
  | 'independentLatency'
  | 'traceLogLevel'
  | 'silentLogLevel'
  | 'trafficStream'
  | 'connectionStream'
  | 'logStream'
  | 'latencyTest'
  | 'connectionsClose'
  | 'connectionsFilterClose'
  | 'customTestUrl'
  | 'nodeLatencyTest'

type Caps = Partial<Record<Cap, boolean>>

const singboxCaps: Caps = {
  latencyTest: true,
  nodeLatencyTest: true,
  trafficStream: true,
  connectionStream: true,
  connectionsClose: true,
  logStream: true,
  traceLogLevel: true,
}

export const can = (cap: Cap): boolean => {
  if (!activeBackend.value) return false

  return singboxCaps[cap] === true
}
