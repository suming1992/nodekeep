import { StartedService } from '@/gen/daemon/started_service_pb'
import type { ProbeFailureKind, ProbeResult } from '@/helper/connectivity'
import { getUrlFromBackend } from '@/helper/utils'
import type { Backend } from '@/types'
import {
  Code,
  ConnectError,
  createClient,
  type Client,
  type Interceptor,
} from '@connectrpc/connect'
import { createGrpcWebTransport } from '@connectrpc/connect-web'

export type SingboxClient = Client<typeof StartedService>

type Endpoint = Omit<Backend, 'uuid'>

export const singboxBaseUrl = (backend: Endpoint) =>
  backend.host ? getUrlFromBackend(backend).replace(/\/+$/, '') : ''

const authInterceptor =
  (secret: string): Interceptor =>
  (next) =>
  (request) => {
    request.header.set('Authorization', `Bearer ${secret}`)
    return next(request)
  }

export const createSingboxClient = (backend: Endpoint): SingboxClient | null => {
  if (backend.type !== 'singbox') return null

  const baseUrl = singboxBaseUrl(backend)

  if (!baseUrl) return null

  return createClient(
    StartedService,
    createGrpcWebTransport({
      baseUrl,
      interceptors: backend.password ? [authInterceptor(backend.password)] : [],
    }),
  )
}

export const classifySingboxError = (error: unknown, aborted = false): ProbeFailureKind => {
  const code = error instanceof ConnectError ? error.code : undefined

  if (code === Code.Unauthenticated || code === Code.PermissionDenied) return 'unauthorized'
  if (aborted || code === Code.DeadlineExceeded || code === Code.Canceled) return 'timeout'
  if (code === Code.Unimplemented) return 'http'
  return 'network'
}

export const normalizeSingboxVersion = (version: unknown) => {
  if (typeof version !== 'string' || !version.trim()) return ''

  return version.includes('sing-box') ? version : `sing-box ${version}`
}

export const probeSingboxChannel = async (
  backend: Endpoint,
  timeout = 10000,
  signal?: AbortSignal,
): Promise<ProbeResult> => {
  const startAt = Date.now()
  const latency = () => Date.now() - startAt
  const client = createSingboxClient(backend)

  if (!client) {
    return { ok: false, latency: 0, kind: 'http', message: 'Invalid sing-box API address' }
  }

  if (signal?.aborted) return { ok: false, latency: 0, kind: 'timeout', message: 'Timeout' }

  const controller = new AbortController()
  const timer = setTimeout(() => controller.abort(), timeout)
  const onAbort = () => controller.abort()

  signal?.addEventListener('abort', onAbort, { once: true })

  try {
    const res = await client.getVersion({}, { signal: controller.signal })

    if (!normalizeSingboxVersion(res.version)) {
      return {
        ok: false,
        latency: latency(),
        kind: 'http',
        message: 'Invalid sing-box API version response',
      }
    }

    return { ok: true, latency: latency() }
  } catch (e) {
    const kind = classifySingboxError(e, controller.signal.aborted)

    return {
      ok: false,
      latency: latency(),
      kind,
      message:
        kind === 'unauthorized'
          ? 'Unauthenticated'
          : kind === 'timeout'
            ? 'Timeout'
            : e instanceof Error
              ? e.message
              : String(e),
    }
  } finally {
    clearTimeout(timer)
    signal?.removeEventListener('abort', onAbort)
  }
}
