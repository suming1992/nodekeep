import { useStorage } from '@/composables/use-storage'
import { betaStorage, inheritsStableSettings } from '@/helper/beta-storage'
import type { Backend } from '@/types'
import { isEqual, omit } from 'lodash'
import { v4 as uuid } from 'uuid'
import { computed, ref } from 'vue'
import { sourceIPLabelList } from './settings'

type StoredBackend = Omit<Backend, 'type'> & {
  type?: string
  singboxChannel?: { protocol?: string; host?: string; port?: string; secret?: string }
}

const hasDriver = (item: { type?: string } | null): item is Backend => item?.type === 'singbox'
const stableBackends = (() => {
  try {
    const entries: unknown = JSON.parse(localStorage.getItem('setup/api-list') ?? '[]')
    return Array.isArray(entries) ? (entries as (StoredBackend | null)[]) : [null]
  } catch {
    return [null]
  }
})()
export const hasLegacyBackendConfiguration = stableBackends.some((item) => !hasDriver(item))
const inheritedBackends = inheritsStableSettings() ? stableBackends.filter(hasDriver) : []
const savedBackends = useStorage<Backend[]>('setup/api-list', inheritedBackends)

export const backendList = computed<Backend[]>({
  get: () => savedBackends.value.filter(hasDriver),
  set: (list) => {
    savedBackends.value = list.filter(hasDriver)
  },
})

const stableActiveUuid = inheritsStableSettings() ? localStorage.getItem('setup/active-uuid') : null
export const activeUuid = useStorage<string>(
  'setup/active-uuid',
  stableActiveUuid && backendList.value.some((item) => item.uuid === stableActiveUuid)
    ? stableActiveUuid
    : '',
)

if (activeUuid.value && !backendList.value.some((item) => item.uuid === activeUuid.value)) {
  activeUuid.value = ''
}
export const activeBackend = computed(() =>
  backendList.value.find((backend) => backend.uuid === activeUuid.value),
)

export const persistBackendsForSettingsReset = () => {
  betaStorage.setItem('setup/api-list', JSON.stringify(backendList.value))
  betaStorage.setItem('setup/active-uuid', activeUuid.value)
}

export const setActiveBackend = (uuid: string) => {
  if (!uuid || backendList.value.some((item) => item.uuid === uuid)) activeUuid.value = uuid
}

export type BackendManagerView =
  { mode: 'list' } | { mode: 'create' } | { mode: 'edit'; uuid: string }

export const backendManagerView = ref<BackendManagerView | null>(null)

export const openBackendManager = (view: BackendManagerView = { mode: 'list' }) => {
  backendManagerView.value = view
}

export const closeBackendManager = () => {
  backendManagerView.value = null
}

export const switchActiveBackend = (direction: 1 | -1) => {
  if (backendList.value.length < 2) {
    return null
  }

  const currentIndex = backendList.value.findIndex((backend) => backend.uuid === activeUuid.value)
  const startIndex = currentIndex >= 0 ? currentIndex : 0
  const nextIndex = (startIndex + direction + backendList.value.length) % backendList.value.length

  const nextBackend = backendList.value[nextIndex]

  if (!nextBackend) {
    return null
  }

  setActiveBackend(nextBackend.uuid)
  return nextBackend
}

export const addBackend = (backend: Omit<Backend, 'uuid'>) => {
  if (!hasDriver(backend)) throw new Error('Expected sing-box gRPC')
  const currentEnd = backendList.value.find((end) => {
    return isEqual(omit(end, 'uuid'), backend)
  })

  if (currentEnd) {
    setActiveBackend(currentEnd.uuid)
    return currentEnd.uuid
  }

  const id = uuid()

  savedBackends.value.push({
    ...backend,
    uuid: id,
  })
  setActiveBackend(id)
  return id
}

export const updateBackend = (uuid: string, backend: Omit<Backend, 'uuid'>) => {
  if (!hasDriver(backend)) throw new Error('Expected sing-box gRPC')
  const index = savedBackends.value.findIndex((end) => end.uuid === uuid && hasDriver(end))
  if (index !== -1) {
    savedBackends.value[index] = {
      ...backend,
      uuid,
    }
  }
}

export const removeBackend = (uuid: string) => {
  if (!backendList.value.some((end) => end.uuid === uuid)) return
  const wasActive = activeUuid.value === uuid

  backendList.value = backendList.value.filter((end) => end.uuid !== uuid)

  if (wasActive) {
    setActiveBackend(backendList.value[0]?.uuid ?? '')
  }

  sourceIPLabelList.value.forEach((label) => {
    if (label.scope && label.scope.includes(uuid)) {
      label.scope = label.scope.filter((scope) => scope !== uuid)
      if (!label.scope.length) {
        delete label.scope
      }
    }
  })
}
