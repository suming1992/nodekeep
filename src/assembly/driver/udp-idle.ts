type Counter = number | bigint

type Observation = {
  start: string | number | bigint
  up: Counter
  down: Counter
  seenAt: number
  idleSince: number
  closing: boolean
}

// Connection feeds normally sample every second. A long gap breaks the observation.
const MAX_SAMPLE_GAP_MS = 5000

const validCounter = (value: Counter) =>
  value >= 0 && (typeof value === 'bigint' || Number.isSafeInteger(value))

export const createUdpIdleTracker = (
  enabled: () => boolean,
  timeout: () => number,
  disconnect: (id: string) => Promise<void>,
) => {
  const observations = new Map<string, Observation>()
  const idleSamples = new Set<string>()

  const forget = (id: string) => {
    observations.delete(id)
    idleSamples.delete(id)
  }

  const reset = () => {
    observations.clear()
    idleSamples.clear()
  }

  const observe = (
    id: string,
    start: string | number | bigint,
    up: Counter,
    down: Counter,
    baseline = false,
  ) => {
    idleSamples.delete(id)
    if (!id || !start || !validCounter(up) || !validCounter(down)) {
      forget(id)
      return
    }

    const now = performance.now()
    const previous = observations.get(id)
    if (
      baseline ||
      !previous ||
      previous.start !== start ||
      now - previous.seenAt > MAX_SAMPLE_GAP_MS ||
      up < previous.up ||
      down < previous.down
    ) {
      observations.set(id, { start, up, down, seenAt: now, idleSince: now, closing: false })
      return
    }

    previous.seenAt = now
    if (up > previous.up || down > previous.down) {
      previous.up = up
      previous.down = down
      previous.idleSince = now
    } else {
      idleSamples.add(id)
    }
  }

  const retain = (ids: ReadonlySet<string>) => {
    for (const id of observations.keys()) if (!ids.has(id)) forget(id)
  }

  const check = () => {
    const limit = timeout()
    for (const id of idleSamples) {
      const observation = observations.get(id)!
      if (
        !observation.closing &&
        limit > 0 &&
        observation.seenAt - observation.idleSince >= limit
      ) {
        observation.closing = true
        void disconnect(id).catch(() => {
          observation.closing = false
        })
      }
    }
    idleSamples.clear()
  }

  return { enabled, observe, forget, reset, retain, check }
}

export type UdpIdleTracker = ReturnType<typeof createUdpIdleTracker>
