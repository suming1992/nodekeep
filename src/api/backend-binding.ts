import { activeBackend } from '@/store/setup'
import type { Backend } from '@/types'
import axios, { CanceledError, type InternalAxiosRequestConfig } from 'axios'
import { watch } from 'vue'

export class BackendSession {
  toJSON() {
    return '[backend session]'
  }
}

type SessionEntry = {
  backend: Backend
  generation: number
}

const sessions = new WeakMap<BackendSession, SessionEntry>()

let generation = 0

watch(
  activeBackend,
  () => {
    generation++
  },
  { flush: 'sync' },
)

declare module 'axios' {
  interface AxiosRequestConfig {
    backendSession?: BackendSession
  }
}

export const captureBackendSession = (): BackendSession | undefined => {
  const backend = activeBackend.value

  if (!backend) return undefined

  const session = new BackendSession()

  sessions.set(session, { backend, generation })

  return session
}

export const sessionBackend = (session?: BackendSession) =>
  session ? sessions.get(session)?.backend : undefined

export const isSessionActive = (session?: BackendSession) => {
  const entry = session ? sessions.get(session) : undefined

  return !!entry && entry.generation === generation && entry.backend === activeBackend.value
}

export const STALE_BACKEND_MESSAGE = 'Request discarded: backend changed'

export const createStaleBackendError = (config?: InternalAxiosRequestConfig) =>
  new CanceledError(STALE_BACKEND_MESSAGE, config)

export const isStaleBackendError = (error: unknown) =>
  axios.isCancel(error) && (error as CanceledError<unknown>).message === STALE_BACKEND_MESSAGE

const OPTIONAL_ENDPOINT_STATUS = new Set([404, 405, 501])

export const isOptionalEndpointMissing = (error: unknown) =>
  axios.isAxiosError(error) &&
  error.response !== undefined &&
  OPTIONAL_ENDPOINT_STATUS.has(error.response.status)
