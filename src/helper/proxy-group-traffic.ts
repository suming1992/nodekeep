import { activeConnections } from '@/assembly/connections'
import { getConnectionChains } from '@/helper'
import { computed, ref } from 'vue'
import { createWasmAggregator, withTypeScriptFallback } from './proxy-group-aggregation'
import wasmUrl from './proxy-group-aggregation.wasm?url&no-inline'

const { ready, aggregate } = withTypeScriptFallback(async () => {
  const response = await fetch(wasmUrl)
  if (!response.ok) throw new Error('Proxy group aggregation module unavailable')
  // ArrayBuffer loading also works on static servers without a WASM MIME mapping.
  const { instance } = await WebAssembly.instantiate(await response.arrayBuffer())
  return createWasmAggregator(instance)
})
const initialized = ref(false)
void ready.then(() => {
  initialized.value = true
})

const speedByProxyGroup = computed(() => {
  // Recompute the current snapshot once the asynchronous module load settles.
  void initialized.value
  return aggregate(activeConnections.value, getConnectionChains)
})

const idle = Object.freeze({ download: 0, upload: 0 })
export const getSpeedByProxyGroup = (name: string) => speedByProxyGroup.value.get(name) ?? idle
