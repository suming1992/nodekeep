// 版本号解析与比较（SemVer 2.0 优先级），供面板后台更新检查使用。纯函数，无副作用。
// - v/V 前缀可有可无，首尾空白会被去掉；主/次/修订号不允许前导零，且必须是安全整数。
// - 构建元数据（+...）不参与比较。
const VERSION_PATTERN =
  /^[vV]?(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$/
const NUMERIC_IDENTIFIER = /^\d+$/
const VALID_PRERELEASE_IDENTIFIER = /^(?:0|[1-9]\d*)$|\D/

export interface ParsedVersion {
  major: number
  minor: number
  patch: number
  prerelease: string[]
}

export const parseVersion = (s: unknown): ParsedVersion | undefined => {
  if (typeof s !== 'string') return undefined

  const match = VERSION_PATTERN.exec(s.trim())

  if (!match) return undefined

  const [major, minor, patch] = [match[1], match[2], match[3]].map(Number)

  if (![major, minor, patch].every(Number.isSafeInteger)) return undefined

  const prerelease = match[4] ? match[4].split('.') : []

  // SemVer：预发布中的纯数字标识不得有前导零（构建元数据不受此限制）
  if (!prerelease.every((id) => VALID_PRERELEASE_IDENTIFIER.test(id))) return undefined

  return {
    major,
    minor,
    patch,
    prerelease,
  }
}

const compareIdentifiers = (a: string, b: string) => {
  const aNumeric = NUMERIC_IDENTIFIER.test(a)
  const bNumeric = NUMERIC_IDENTIFIER.test(b)

  if (aNumeric && bNumeric) {
    // 数字标识按数值比较；超长数字用 BigInt 避免精度丢失
    const diff = BigInt(a) - BigInt(b)

    return diff === 0n ? 0 : diff > 0n ? 1 : -1
  }

  if (aNumeric) return -1
  if (bNumeric) return 1

  return a === b ? 0 : a > b ? 1 : -1
}

// 返回 -1 / 0 / 1；任一方无法解析时返回 undefined
export const compareVersions = (a: unknown, b: unknown): -1 | 0 | 1 | undefined => {
  const va = parseVersion(a)
  const vb = parseVersion(b)

  if (!va || !vb) return undefined

  for (const key of ['major', 'minor', 'patch'] as const) {
    if (va[key] !== vb[key]) return va[key] > vb[key] ? 1 : -1
  }

  const pa = va.prerelease
  const pb = vb.prerelease

  // 无预发布的正式版高于同核心的预发布版
  if (!pa.length || !pb.length) {
    return pa.length === pb.length ? 0 : pa.length ? -1 : 1
  }

  for (let i = 0; i < Math.min(pa.length, pb.length); i++) {
    const result = compareIdentifiers(pa[i], pb[i])

    if (result) return result as -1 | 1
  }

  return pa.length === pb.length ? 0 : pa.length > pb.length ? 1 : -1
}

// 只有远端为可解析的正式版、本地可解析、且远端严格高于本地时才为 true
export const isConfirmedNewerRelease = (remoteTag: unknown, localVersion: unknown): boolean => {
  const remote = parseVersion(remoteTag)

  if (!remote || remote.prerelease.length || !parseVersion(localVersion)) return false

  return compareVersions(remoteTag, localVersion) === 1
}
