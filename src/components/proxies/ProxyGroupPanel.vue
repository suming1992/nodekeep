<template>
  <div
    v-if="proxyGroup"
    class="flex flex-col gap-3 p-4"
    :data-group-name="proxyGroup.name"
    @contextmenu.prevent.stop="handlerLatencyTest"
  >
    <div>
      <ProxyGroupHeaderForMobile
        v-if="isMiddleScreen"
        :name="name"
        :proxies-count="proxiesCount"
        :is-latency-testing="isLatencyTesting"
        :display-content="true"
        @latency-test="handlerLatencyTest"
      />
      <ProxyGroupHeader
        v-else
        :name="name"
        :proxies-count="proxiesCount"
        :is-latency-testing="isLatencyTesting"
        @latency-test="handlerLatencyTest"
      />
    </div>
    <Component
      :is="groupProxiesByProvider ? ProxiesByProvider : ProxiesContent"
      :name="name"
      :now="proxyGroup.now"
      :render-proxies="renderProxies"
    />
  </div>
</template>

<script setup lang="ts">
import { can } from '@/assembly/backend'
import { proxyGroupLatencyTest, proxyMap } from '@/assembly/proxies'
import {
  backendSessionSeq,
  captureUiSession,
  isBackendSwitching,
} from '@/composables/use-backend-session'
import { useRenderProxyList } from '@/composables/use-render-proxy-list'
import { isMiddleScreen } from '@/helper/utils'
import { groupProxiesByProvider } from '@/store/settings'
import { computed, ref, watch } from 'vue'
import ProxiesByProvider from './ProxiesByProvider.vue'
import ProxiesContent from './ProxiesContent.vue'
import ProxyGroupHeader from './ProxyGroupHeader.vue'
import ProxyGroupHeaderForMobile from './ProxyGroupHeaderForMobile.vue'

const props = defineProps<{
  name: string
}>()

const proxyGroup = computed(() => proxyMap.value[props.name])
const allProxies = computed(() => proxyGroup.value?.all ?? [])
const { proxiesCount, renderProxies } = useRenderProxyList(allProxies, props.name)

const isLatencyTesting = ref(false)
watch(backendSessionSeq, () => {
  isLatencyTesting.value = false
})
const handlerLatencyTest = async () => {
  if (isLatencyTesting.value || isBackendSwitching.value || !can('latencyTest')) return

  const isCurrentSession = captureUiSession()
  isLatencyTesting.value = true
  try {
    await proxyGroupLatencyTest(props.name)
  } finally {
    if (isCurrentSession()) isLatencyTesting.value = false
  }
}
</script>
