// 面板自身更新（版本查询）与内核侧 UI 下载（Mihomo /upgrade/ui）的判定逻辑。
// 纯函数 + 依赖注入：不依赖 Vue / store / 浏览器，可在 Node 中直接导入测试。
//
// 两件事严格区分：
// 1) 面板自身更新查询：只走 UPDATE（src/config/brand.ts）。source 为 'disabled' 时零请求、不提示；
//    启用时只查自有 Release，任何不确定（不可达、非 2xx、响应非法、tag 不能按 SemVer 比较、
//    assets 中没有 dist.zip、不比本地新）一律不提示，绝不回退上游。
// 2) 内核侧 UI 下载：Mihomo 的 /upgrade/ui 从内核配置的 external-ui-url 下载，面板无法读取或确认该目标，
//    因此永远不自动调用，只暴露“需手动”状态与理由码；sing-box / dae / 未知内核判定为不可用。
import { UPDATE, type UpdateSource } from '../config/brand.ts'
import { isConfirmedNewerRelease, parseVersion } from './version-compare.ts'

export interface PanelUpdateConfig {
  readonly source: UpdateSource
  readonly releasesApi: string
  readonly distAsset: string
}

export type PanelUpdateReason =
  | 'source-disabled' // 未启用更新源：零请求
  | 'capability-unavailable' // 当前内核无面板升级能力（sing-box、dae、未知内核）：零请求
  | 'request-failed' // 不可达 / 网络错误
  | 'http-error' // 非 2xx
  | 'invalid-response' // 响应不是对象或 JSON 解析失败
  | 'invalid-tag' // tag_name 无法按 SemVer 解析
  | 'missing-asset' // assets 中没有 distAsset
  | 'not-newer' // 不比本地新，或本地版本不可比较
  | 'available'

export interface PanelUpdateResult {
  reason: PanelUpdateReason
  available: boolean
  url?: string
}

// 只有 source === 'nodekeep' 且地址为 https 时才返回查询地址；否则 undefined（调用方据此零请求）。
export const resolvePanelUpdateUrl = (config: PanelUpdateConfig = UPDATE): string | undefined => {
  if (config.source !== 'nodekeep') return undefined
  try {
    if (new URL(config.releasesApi).protocol !== 'https:') return undefined
  } catch {
    return undefined
  }
  return config.releasesApi
}

const hasDistAsset = (assets: unknown, distAsset: string) =>
  Array.isArray(assets) &&
  assets.some(
    (asset) =>
      !!asset && typeof asset === 'object' && (asset as { name?: unknown }).name === distAsset,
  )

export const evaluatePanelRelease = (
  release: unknown,
  localVersion: string,
  distAsset: string,
): PanelUpdateReason => {
  if (!release || typeof release !== 'object' || Array.isArray(release)) return 'invalid-response'
  const { tag_name, assets } = release as { tag_name?: unknown; assets?: unknown }
  if (!parseVersion(tag_name)) return 'invalid-tag'
  if (!hasDistAsset(assets, distAsset)) return 'missing-asset'
  return isConfirmedNewerRelease(tag_name, localVersion) ? 'available' : 'not-newer'
}

// fetchPanelUpdateWithCache 对非 2xx 抛 `Fetch failed: <status> ...`，JSON 错误为 SyntaxError，其余视为不可达
export const classifyPanelUpdateError = (error: unknown): PanelUpdateReason => {
  if (error instanceof SyntaxError) return 'invalid-response'
  if (error instanceof Error && error.message.startsWith('Fetch failed:')) return 'http-error'
  return 'request-failed'
}

export interface PanelUpdateDeps {
  config: PanelUpdateConfig
  localVersion: string
  // 会话仍有效且当前内核具备面板升级能力；查询前后各复核一次
  isActive: () => boolean
  fetchRelease: (url: string, version: string) => Promise<unknown>
}

export const runPanelUpdateCheck = async ({
  config,
  localVersion,
  isActive,
  fetchRelease,
}: PanelUpdateDeps): Promise<PanelUpdateResult> => {
  const url = resolvePanelUpdateUrl(config)
  if (!url) return { reason: 'source-disabled', available: false }
  if (!isActive()) return { reason: 'capability-unavailable', available: false }

  let release: unknown
  try {
    release = await fetchRelease(url, localVersion)
  } catch (e) {
    return { reason: classifyPanelUpdateError(e), available: false, url }
  }

  if (!isActive()) return { reason: 'capability-unavailable', available: false, url }
  const reason = evaluatePanelRelease(release, localVersion, config.distAsset)
  return { reason, available: reason === 'available', url }
}

// ---------- 内核侧 UI 下载（Mihomo /upgrade/ui） ----------
// 'auto' 仅在能确认内核下载目标时才可能出现；当前面板无从确认 external-ui-url，因此不会返回 'auto'。
export type KernelUIUpgradeMode = 'unsupported' | 'manual' | 'auto'
export type KernelUIUpgradeReason =
  | 'core-unsupported' // sing-box（Clash API 与原生 gRPC-Web）、dae、未知内核
  | 'kernel-target-unverified' // Mihomo：下载目标由内核 external-ui-url 决定，面板无法确认

export interface KernelUIUpgradeStatus {
  mode: KernelUIUpgradeMode
  reason: KernelUIUpgradeReason
}

export const resolveKernelUIUpgrade = (dashboardUpgradeCapable: boolean): KernelUIUpgradeStatus =>
  dashboardUpgradeCapable
    ? { mode: 'manual', reason: 'kernel-target-unverified' }
    : { mode: 'unsupported', reason: 'core-unsupported' }

export const shouldAutoUpgradeKernelUI = (
  result: PanelUpdateResult,
  autoUpgrade: boolean,
  kernel: KernelUIUpgradeStatus,
) => result.available && autoUpgrade && kernel.mode === 'auto'
