import { showNotification } from '@/helper/notification'
import { getUrlFromBackend } from '@/helper/utils'
import { activeUuid, backendManagerView, openBackendManager } from '@/store/setup'
import axios, { AxiosError, type AxiosAdapter } from 'axios'
import { nextTick } from 'vue'
import {
  captureBackendSession,
  createStaleBackendError,
  isSessionActive,
  isStaleBackendError,
  sessionBackend,
} from './backend-binding'
import { daeBearer, dropDaeSession, ensureDaeSession, isDaePasswordMode } from './dae-auth'

declare module 'axios' {
  interface AxiosRequestConfig {
    daeReauth?: boolean
  }
}

const transportAdapter = axios.defaults.adapter

const sessionAdapter: AxiosAdapter = async (config) => {
  const session = config.backendSession
  const backend = sessionBackend(session)

  if (session && !isSessionActive(session)) throw createStaleBackendError(config)

  if (backend && isDaePasswordMode(backend)) {
    const token = await ensureDaeSession(backend).catch(() => '')

    if (!isSessionActive(session)) throw createStaleBackendError(config)

    if (token) {
      config.headers.set('Authorization', 'Bearer ' + token)
    } else {
      config.headers.delete('Authorization')
    }
  }

  return axios.getAdapter(transportAdapter)(config)
}

axios.defaults.adapter = sessionAdapter

axios.interceptors.request.use(
  (config) => {
    const session = config.backendSession ?? captureBackendSession()

    if (!session) return config

    config.backendSession = session
    // AxiosError.toJSON() includes the request config, even for discarded responses.
    config.redact = [...new Set([...(config.redact ?? []), 'Authorization', 'data'])]

    if (!isSessionActive(session)) throw createStaleBackendError(config)

    const backend = sessionBackend(session)!

    config.baseURL = getUrlFromBackend(backend)

    if (!isDaePasswordMode(backend)) {
      if (backend.password) {
        config.headers.set('Authorization', 'Bearer ' + backend.password)
      } else {
        config.headers.delete('Authorization')
      }
    }

    return config
  },
  null,
  { synchronous: true },
)

axios.interceptors.response.use(
  (response) => {
    const session = response.config.backendSession

    if (session && !isSessionActive(session)) {
      return Promise.reject(createStaleBackendError(response.config))
    }

    return response
  },
  async (
    error: AxiosError<{
      message: string
    }>,
  ) => {
    if (isStaleBackendError(error)) return Promise.reject(error)

    const config = error.config
    const session = config?.backendSession

    if (session && !isSessionActive(session)) {
      return Promise.reject(createStaleBackendError(config))
    }

    const backend = sessionBackend(session)

    if (
      error.status === 401 &&
      backend &&
      isDaePasswordMode(backend) &&
      config &&
      !config.daeReauth
    ) {
      const current = daeBearer(backend)

      if (!current || config.headers?.Authorization === `Bearer ${current}`) {
        dropDaeSession(backend)
      }

      try {
        await ensureDaeSession(backend)

        return await axios.request({ ...config, daeReauth: true })
      } catch (retryError) {
        if (axios.isAxiosError(retryError)) throw retryError
      }

      if (!isSessionActive(session)) {
        return Promise.reject(createStaleBackendError(config))
      }
    }

    const uuid = backend?.uuid ?? activeUuid.value

    if (error.status === 401 && uuid && activeUuid.value === uuid) {
      const alreadyEditing =
        backendManagerView.value?.mode === 'edit' && backendManagerView.value.uuid === uuid

      if (!alreadyEditing) {
        openBackendManager({ mode: 'edit', uuid })
        nextTick(() => {
          showNotification({ content: 'unauthorizedTip' })
        })
      }
    }

    return Promise.reject(error)
  },
)
