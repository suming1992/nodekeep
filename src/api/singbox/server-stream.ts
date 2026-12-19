import type { Backend } from '@/types'
import type { DescMessage, MessageInitShape, MessageShape } from '@bufbuild/protobuf'
import { singboxBaseUrl } from './client'
import { GrpcWebSocketStream } from './websocket'

export interface ServerStreamMethod<Req extends DescMessage, Res extends DescMessage> {
  readonly name: string
  readonly parent: { readonly typeName: string }
  readonly input: Req
  readonly output: Res
}

export interface StreamHandle {
  close: () => void
}

export class GrpcStreamError extends Error {
  constructor(
    readonly code: number | null,
    message: string,
  ) {
    super(message)
    this.name = 'GrpcStreamError'
  }
}

export const FATAL_STREAM_CODES = new Set([7, 12, 16])

export const isFatalStreamError = (error: unknown) =>
  error instanceof GrpcStreamError && error.code !== null && FATAL_STREAM_CODES.has(error.code)

export interface StreamMessageInfo {
  first: boolean
  reconnected: boolean
}

const serverStream = <Req extends DescMessage, Res extends DescMessage>(
  backend: Backend,
  method: ServerStreamMethod<Req, Res>,
  request: MessageInitShape<Req>,
  signal: AbortSignal,
): AsyncIterable<MessageShape<Res>> => ({
  [Symbol.asyncIterator]() {
    const baseUrl = singboxBaseUrl(backend)

    if (!baseUrl) throw new Error('sing-box backend unavailable')

    const queue: MessageShape<Res>[] = []
    let finished = false
    let failure: GrpcStreamError | null = null
    let notify: (() => void) | null = null

    const wake = () => {
      notify?.()
      notify = null
    }

    const stream = new GrpcWebSocketStream({
      baseUrl,
      secret: backend.password || '',
      service: method.parent.typeName,
      method: method.name,
      requestSchema: method.input,
      responseSchema: method.output,
      onMessage: (msg) => {
        queue.push(msg)
        wake()
      },
      onEnd: (status, error) => {
        finished = true
        if (error) failure = new GrpcStreamError(null, error)
        else if (status && status.code !== 0)
          failure = new GrpcStreamError(
            status.code,
            `grpc-status ${status.code}: ${status.message}`,
          )
        wake()
      },
    })

    stream.send(request)
    stream.finishSend()

    const onAbort = () => {
      finished = true
      stream.close()
      wake()
    }

    signal.addEventListener('abort', onAbort, { once: true })

    const finish = (): IteratorResult<MessageShape<Res>> => {
      signal.removeEventListener('abort', onAbort)
      stream.close()
      return { value: undefined, done: true }
    }

    return {
      async next(): Promise<IteratorResult<MessageShape<Res>>> {
        for (;;) {
          if (queue.length) return { value: queue.shift()!, done: false }
          if (finished) {
            const result = finish()

            if (failure && !signal.aborted) throw failure
            return result
          }
          await new Promise<void>((resolve) => {
            notify = resolve
          })
        }
      },
      async return(): Promise<IteratorResult<MessageShape<Res>>> {
        finished = true
        return finish()
      },
    }
  },
})

export const MAX_RECONNECT_DELAY = 15000

export const subscribeServerStream = <Req extends DescMessage, Res extends DescMessage>(
  backend: Backend,
  method: ServerStreamMethod<Req, Res>,
  request: MessageInitShape<Req>,
  onMessage: (msg: MessageShape<Res>, info: StreamMessageInfo) => void,
  onError?: (error: unknown, fatal: boolean) => void,
  onDisconnect?: () => void,
): StreamHandle => {
  let controller: AbortController | null = null
  let closed = false
  let attempt = 0
  let connections = 0
  let retryTimer: ReturnType<typeof setTimeout> | undefined
  let wakeRetry: (() => void) | undefined

  const loop = async () => {
    while (!closed) {
      controller = new AbortController()
      connections += 1

      const reconnected = connections > 1
      let first = true
      let fatal = false

      try {
        for await (const msg of serverStream(backend, method, request, controller.signal)) {
          if (closed) return
          attempt = 0
          onMessage(msg, { first, reconnected })
          first = false
        }
      } catch (error) {
        if (closed) return

        fatal = isFatalStreamError(error)

        onError?.(error, fatal)
      }
      if (closed) return
      if (!first) onDisconnect?.()
      if (fatal) {
        closed = true
        return
      }

      const delay = Math.min(1000 * 2 ** attempt, MAX_RECONNECT_DELAY)

      attempt += 1
      await new Promise<void>((resolve) => {
        wakeRetry = resolve
        retryTimer = setTimeout(resolve, delay)
      })
    }
  }

  void loop()

  return {
    close: () => {
      closed = true
      clearTimeout(retryTimer)
      wakeRetry?.()
      controller?.abort()
    },
  }
}
