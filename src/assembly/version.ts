import DaeLogo from '@/assets/images/dae.jpg'
import HonkLogo from '@/assets/images/honk.svg'
import MetacubexLogo from '@/assets/images/metacubex.jpg'
import SingboxLogo from '@/assets/images/sing-box.svg'
import { UPDATE } from '@/config/brand'
import { MIHOMO, MIHOMO_CHANNEL } from '@/constant'
import { fetchWithLocalCache } from '@/helper/cache'
import {
  resolveKernelUIUpgrade,
  resolvePanelUpdateUrl,
  runPanelUpdateCheck,
  shouldAutoUpgradeKernelUI,
  type PanelUpdateReason,
} from '@/helper/panel-update'
import { fetchPanelUpdateWithCache } from '@/helper/panel-update-cache'
import { getRequestErrorMessage } from '@/helper/request-error'
import { autoUpgradeCore, autoUpgradeDashboard, checkUpgradeCore } from '@/store/settings'
import { activeBackend } from '@/store/setup'
import type { Backend } from '@/types'
import { computed, nextTick, ref } from 'vue'
import { can, core, Core, resetCore } from './backend'
import { fetchCapabilities, resetCapabilities } from './capabilities'
import { driver, type VersionInfo } from './driver'
import { captureSession } from './session-guard'

export const version = ref()
export const singboxApiVersion = ref<number>()
export const isCoreUpdateAvailable = ref(false)
export const isUIUpdateAvailable = ref(false)
// 面板更新检查的结论理由码（供界面选择文案）；undefined 表示尚未检查
export const panelUpdateReason = ref<PanelUpdateReason>()
// 内核侧 UI 下载（Mihomo /upgrade/ui）状态：与面板自身更新分离，目标不可确认时只能手动
export const kernelUIUpgrade = computed(() => resolveKernelUIUpgrade(can('dashboardUpgrade')))
export const zashboardVersion = ref(__APP_VERSION__)

export type BackendProbe = {
  uuid: string
  status: 'probing' | 'connected' | 'failed'
  latency: number
  message: string
}

export const backendProbe = ref<BackendProbe | undefined>()

const detectCore = (backend: Backend, name: string, meta?: boolean): Core => {
  if (backend.type === 'dae') return Core.Dae
  if (backend.type === 'singbox') return Core.Singbox
  if (/\bsing[- ]?box\b/i.test(name)) return Core.Singbox
  if (/\bhonk\b/i.test(name)) return Core.Honk
  // Compatible servers also return plain version numbers. Require a positive signal.
  if (meta === true || /\b(mihomo|clash\.meta)\b/i.test(name)) return Core.Mihomo
  return Core.Unknown
}

export const coreBrand = computed(() => {
  switch (core.value) {
    case Core.Singbox:
      return { logo: SingboxLogo, url: 'https://github.com/SagerNet/sing-box' }
    case Core.Honk:
      return { logo: HonkLogo, url: 'https://github.com/Glassyiris/honk' }
    case Core.Dae:
      return { logo: DaeLogo, url: 'https://github.com/daeuniverse/dae' }
    case Core.Mihomo:
      return {
        logo: MetacubexLogo,
        url: MIHOMO_CHANNEL[mihomo.value?.[0] ?? MIHOMO.Meta].url,
      }
    default:
      return { logo: '', url: '' }
  }
})

export const mihomo = computed<[MIHOMO, string] | undefined>(() => {
  if (core.value !== Core.Mihomo) return undefined

  const match = /(alpha-smart|alpha|beta|meta)-?(\w+)/.exec(version.value)
  switch (match?.[1]) {
    case 'alpha':
      return [MIHOMO.Alpha, match[2] ?? version.value]
    case 'alpha-smart':
      return [MIHOMO.Smart, match[2] ?? version.value]
    case 'meta':
      return [MIHOMO.Meta, match[2] ?? version.value]
    default:
      return [MIHOMO.Meta, version.value]
  }
})

export const restartCore = async () => {
  if (!can('coreRestart')) throw new Error('unsupported')
  await driver().system.restartCore()
}

export const upgradeCore = async (channel: 'release' | 'alpha' | 'auto') => {
  if (!can('coreUpgrade') || activeBackend.value?.disableUpgradeCore) throw new Error('unsupported')
  await driver().system.upgradeCore(channel)
}

export const upgradeUI = async () => {
  if (!can('dashboardUpgrade')) throw new Error('unsupported')
  await driver().system.upgradeUI()
}

const probeBackendVersion = async (backend: Backend) => {
  const startAt = Date.now()
  const current = captureSession()
  let info: VersionInfo

  try {
    const result = await driver().system.fetchVersion()
    info = typeof result === 'string' ? { version: result } : result
  } catch (e) {
    if (current()) {
      backendProbe.value = {
        uuid: backend.uuid,
        status: 'failed',
        latency: 0,
        message: getRequestErrorMessage(e),
      }
    }
    throw e
  }

  if (!current()) return

  version.value = info.version
  singboxApiVersion.value = backend.type === 'singbox' ? info.apiVersion : undefined
  core.value = detectCore(backend, info.version, info.meta)

  if (backend.type === 'dae') {
    await fetchCapabilities()
    if (!current()) return
  }

  backendProbe.value = {
    uuid: backend.uuid,
    status: 'connected',
    latency: Date.now() - startAt,
    message: '',
  }

  if (!can('coreUpdateCheck') || !checkUpgradeCore.value || backend.disableUpgradeCore) return

  const available = await fetchIsCoreUpdateAvailable()
  if (
    !current() ||
    !can('coreUpdateCheck') ||
    !checkUpgradeCore.value ||
    backend.disableUpgradeCore
  )
    return
  isCoreUpdateAvailable.value = available

  if (isCoreUpdateAvailable.value && autoUpgradeCore.value) {
    upgradeCore('auto').catch(() => {})
  }
}

let probe: Promise<void> = Promise.resolve()

export const coreReady = async () => {
  await nextTick()
  await probe
}

export const probeActiveBackend = () => {
  const backend = activeBackend.value

  resetCore()
  resetCapabilities()
  version.value = ''
  singboxApiVersion.value = undefined
  isCoreUpdateAvailable.value = false
  isUIUpdateAvailable.value = false
  panelUpdateReason.value = undefined
  backendProbe.value = backend
    ? { uuid: backend.uuid, status: 'probing', latency: 0, message: '' }
    : undefined

  probe = backend ? probeBackendVersion(backend).catch(() => {}) : Promise.resolve()
  return probe
}

const fetchIsCoreUpdateAvailable = async () => {
  const versionNumber = mihomo.value?.[1] ?? version.value
  const { assets } = await fetchWithLocalCache<{ assets: { name: string }[] }>(
    MIHOMO_CHANNEL[mihomo.value?.[0] ?? MIHOMO.Meta].check_update_url,
    versionNumber,
  )

  return !assets.some(({ name }) => name.includes(versionNumber))
}

export const checkUIUpdate = async () => {
  // 未启用更新源：零请求、不提示，也不等待内核探测
  if (!resolvePanelUpdateUrl(UPDATE)) {
    panelUpdateReason.value = 'source-disabled'
    return
  }

  const current = captureSession()
  await coreReady()
  if (!current()) return

  const result = await runPanelUpdateCheck({
    config: UPDATE,
    localVersion: zashboardVersion.value,
    isActive: () => current() && can('dashboardUpgrade'),
    fetchRelease: fetchPanelUpdateWithCache,
  })

  if (!current()) return
  panelUpdateReason.value = result.reason
  isUIUpdateAvailable.value = result.available

  // 内核下载目标（external-ui-url）不可确认时绝不自动调用 /upgrade/ui
  if (shouldAutoUpgradeKernelUI(result, autoUpgradeDashboard.value, kernelUIUpgrade.value)) {
    upgradeUI().catch(() => {})
  }
}
