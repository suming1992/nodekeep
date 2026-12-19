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

export const downloadSpeedByProxyGroup = computed(() => {
  // Recompute the current snapshot once the asynchronous module load settles.
  void initialized.value
  return aggregate(activeConnections.value, getConnectionChains)
})

export const getDownloadSpeedByProxyGroup = (name: string) =>
  downloadSpeedByProxyGroup.value.get(name) ?? 0
