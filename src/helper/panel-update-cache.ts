// 面板更新检查专用缓存（IndexedDB）。
// 同源所有标签页共享同一份结果；互斥依赖 IndexedDB 对范围重叠的 readwrite 事务跨标签页串行执行，
// 不依赖 Web Locks，http 部署同样适用。内核更新检查仍走 helper/cache.ts 的 fetchWithLocalCache。
//
// 事务 1：一次性迁移旧 localStorage 缓存 → 有效则命中 → 否则领票，并在写计数成功回调里同步发起 fetch，
//         使实际请求入口顺序等于票号顺序。只有事务提交后票号才有效。
// 事务 2：复读；已有合法条目且票号不小于本次时不写入，返回该条目；否则写入本次结果。
// IndexedDB 不可用或任一事务失败时，本页只返回自己的响应，不读写共享结果，也从不写 localStorage。
//
// 条目按 [更新源 URL, 应用版本] 分键：不同应用版本各自一条，互不覆盖、互不删除；
// 票号计数与迁移标记仍按 URL 存放，所有版本共用一个计数，跨版本的发起顺序依旧可信。
// 三版遗留的纯 URL 字符串键条目不再读、写或删除。
const CACHE_DURATION = 1000 * 60 * 60
const DATABASE_NAME = 'nodekeep-beta/zashboard-cache'
const DATABASE_VERSION = 1
const ENTRY_STORE = 'panel-update'
const META_STORE = 'panel-update-meta'
const OPEN_TIMEOUT = 3000

interface PanelUpdateEntry<T> {
  timestamp: number
  version: string
  data: T
  seq: number
}

interface PanelUpdateMeta {
  counter: number
  migrated: boolean
}

type Claim<T> =
  | { kind: 'hit'; data: T }
  | { kind: 'ticket'; ticket: number; response: Promise<Response> }
  | { kind: 'untrusted'; response?: Promise<Response> }

let connection: Promise<IDBDatabase> | undefined

const entryKey = (url: string, version: string): IDBValidKey => [url, version]

const isFresh = <T>(entry: unknown, version: string): entry is PanelUpdateEntry<T> => {
  if (!entry || typeof entry !== 'object') return false
  const { timestamp, version: entryVersion } = entry as Partial<PanelUpdateEntry<T>>
  return (
    typeof timestamp === 'number' &&
    Number.isFinite(timestamp) &&
    Date.now() - timestamp < CACHE_DURATION &&
    entryVersion === version &&
    'data' in entry
  )
}

const seqOf = (entry: unknown) => {
  const seq = (entry as Partial<PanelUpdateEntry<unknown>> | undefined)?.seq
  return typeof seq === 'number' && Number.isFinite(seq) && seq > 0 ? seq : 0
}

// 只读：旧版 fetchWithLocalCache 写下的 'cache/' + url
const readLegacyEntry = <T>(url: string, version: string): PanelUpdateEntry<T> | undefined => {
  try {
    const legacy: unknown = JSON.parse(globalThis.localStorage?.getItem('cache/' + url) ?? 'null')
    if (isFresh<T>(legacy, version)) {
      return { timestamp: legacy.timestamp, version: legacy.version, data: legacy.data, seq: 0 }
    }
  } catch {
    // 坏 JSON 或无法访问 localStorage：不导入
  }
}

const openDatabase = () => {
  if (connection) return connection

  const opening = new Promise<IDBDatabase>((resolve, reject) => {
    const idb = globalThis.indexedDB
    if (!idb) {
      reject(new Error('IndexedDB unavailable'))
      return
    }

    let settled = false
    const fail = (error: unknown) => {
      if (settled) return
      settled = true
      clearTimeout(timer)
      reject(error)
    }
    const timer = setTimeout(() => fail(new Error('IndexedDB open timeout')), OPEN_TIMEOUT)

    let request: IDBOpenDBRequest
    try {
      request = idb.open(DATABASE_NAME, DATABASE_VERSION)
    } catch (e) {
      fail(e)
      return
    }

    request.onupgradeneeded = () => {
      const db = request.result
      if (!db.objectStoreNames.contains(ENTRY_STORE)) db.createObjectStore(ENTRY_STORE)
      if (!db.objectStoreNames.contains(META_STORE)) db.createObjectStore(META_STORE)
    }
    request.onblocked = () => fail(new Error('IndexedDB open blocked'))
    request.onerror = () => fail(request.error)
    request.onsuccess = () => {
      const db = request.result
      if (settled) {
        db.close()
        return
      }
      settled = true
      clearTimeout(timer)
      db.onversionchange = () => {
        db.close()
        if (connection === opening) connection = undefined
      }
      db.onclose = () => {
        if (connection === opening) connection = undefined
      }
      resolve(db)
    }
  })

  connection = opening
  opening.catch(() => {
    if (connection === opening) connection = undefined
  })
  return opening
}

const claimTicket = <T>(db: IDBDatabase, url: string, version: string) =>
  new Promise<Claim<T>>((resolve) => {
    let claim: Claim<T> = { kind: 'untrusted' }
    let response: Promise<Response> | undefined
    const untrusted = () => resolve({ kind: 'untrusted', response })

    let tx: IDBTransaction
    try {
      tx = db.transaction([ENTRY_STORE, META_STORE], 'readwrite')
    } catch {
      untrusted()
      return
    }
    tx.oncomplete = () => resolve(claim)
    tx.onabort = untrusted
    tx.onerror = untrusted

    const entries = tx.objectStore(ENTRY_STORE)
    const metas = tx.objectStore(META_STORE)
    const key = entryKey(url, version)
    const metaRequest = metas.get(url)

    metaRequest.onsuccess = () => {
      const stored = metaRequest.result as Partial<PanelUpdateMeta> | undefined
      const meta: PanelUpdateMeta = {
        counter:
          typeof stored?.counter === 'number' && Number.isFinite(stored.counter)
            ? stored.counter
            : 0,
        migrated: stored?.migrated === true,
      }
      const entryRequest = entries.get(key)

      entryRequest.onsuccess = () => {
        let entry: unknown = entryRequest.result

        if (!meta.migrated) {
          // 一次性兼容：仅导入有效的旧缓存（seq 0，保留原 timestamp）；无论是否导入都写迁移标记
          meta.migrated = true
          const legacy = entry === undefined ? readLegacyEntry<T>(url, version) : undefined
          if (legacy) {
            entries.put(legacy, key)
            entry = legacy
          }
          if (isFresh<T>(entry, version)) metas.put(meta, url)
        }

        if (isFresh<T>(entry, version)) {
          claim = { kind: 'hit', data: entry.data }
          return
        }

        // 只删除本版本键下过期或损坏的条目
        if (entry !== undefined) entries.delete(key)

        const ticket = Math.max(meta.counter, seqOf(entry)) + 1
        const counterRequest = metas.put({ counter: ticket, migrated: true }, url)

        counterRequest.onsuccess = () => {
          // 同步发起请求：下一张票的事务要等本事务提交后才能开始，入口顺序因此与票号一致
          response = fetch(url)
          response.catch(() => {})
          claim = { kind: 'ticket', ticket, response }
        }
      }
    }
  })

const commitResult = <T>(db: IDBDatabase, url: string, version: string, ticket: number, data: T) =>
  new Promise<T>((resolve) => {
    let result = data
    const keep = () => resolve(data)

    let tx: IDBTransaction
    try {
      tx = db.transaction([ENTRY_STORE, META_STORE], 'readwrite')
    } catch {
      keep()
      return
    }
    tx.oncomplete = () => resolve(result)
    tx.onabort = keep
    tx.onerror = keep

    const entries = tx.objectStore(ENTRY_STORE)
    const key = entryKey(url, version)
    const entryRequest = entries.get(key)

    entryRequest.onsuccess = () => {
      const existing: unknown = entryRequest.result

      if (isFresh<T>(existing, version) && seqOf(existing) >= ticket) {
        result = existing.data
        return
      }

      entries.put(
        { timestamp: Date.now(), version, data, seq: ticket } satisfies PanelUpdateEntry<T>,
        key,
      )
    }
  })

const readResponse = async <T>(response: Promise<Response>): Promise<T> => {
  const res = await response
  if (!res.ok) {
    throw new Error(`Fetch failed: ${res.status} ${res.statusText}`)
  }

  return (await res.json()) as T
}

export const fetchPanelUpdateWithCache = async <T>(url: string, version: string): Promise<T> => {
  let db: IDBDatabase
  try {
    db = await openDatabase()
  } catch (e) {
    console.warn('Panel update cache unavailable, fetching without cache', e)
    return readResponse<T>(fetch(url))
  }

  const claim = await claimTicket<T>(db, url, version)

  if (claim.kind === 'hit') return claim.data

  if (claim.kind === 'untrusted') {
    console.warn('Panel update cache transaction failed, result will not be shared', url)
    return readResponse<T>(claim.response ?? fetch(url))
  }

  const data = await readResponse<T>(claim.response)
  return commitResult(db, url, version, claim.ticket, data)
}
