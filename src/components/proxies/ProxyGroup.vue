<template>
  <CollapseCard
    :name="proxyGroup.name"
    :force-open="forceOpen"
    :data-group-name="proxyGroup.name"
    @contextmenu.prevent.stop="handlerLatencyTest"
  >
    <template v-slot:title>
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
    </template>
    <template v-slot:preview>
      <ProxyPreview
        :nodes="renderProxies"
        :now="proxyGroup.now"
        :group-name="proxyGroup.name"
        :selectable="isSelectable"
        @nodeclick="isSelectable && selectProxyNode(name, $event)"
      />
    </template>
    <template v-slot:content>
      <Component
        :is="groupProxiesByProvider ? ProxiesByProvider : ProxiesContent"
        :name="name"
        :now="proxyGroup.now"
        :render-proxies="renderProxies"
      />
    </template>
  </CollapseCard>
</template>

<script setup lang="ts">
import { can } from '@/assembly/backend'
import { proxyGroupLatencyTest, proxyMap } from '@/assembly/proxies'
import {
  backendSessionSeq,
  captureUiSession,
  isBackendSwitching,
} from '@/composables/use-backend-session'
import { useBounceOnVisible } from '@/composables/use-bounce-on-visible'
import { selectProxyNode } from '@/composables/use-proxy-selection'
import { useRenderProxyList } from '@/composables/use-render-proxy-list'
import { isMiddleScreen } from '@/helper/utils'
import { groupProxiesByProvider } from '@/store/settings'
import { computed, ref, watch } from 'vue'
import CollapseCard from '../common/CollapseCard.vue'
import ProxiesByProvider from './ProxiesByProvider.vue'
import ProxiesContent from './ProxiesContent.vue'
import ProxyGroupHeader from './ProxyGroupHeader.vue'
import ProxyGroupHeaderForMobile from './ProxyGroupHeaderForMobile.vue'
import ProxyPreview from './ProxyPreview.vue'

const props = defineProps<{
  name: string
  forceOpen?: boolean
}>()
const proxyGroup = computed(() => proxyMap.value[props.name])
const isSelectable = computed(() => proxyGroup.value?.selectable !== false)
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

useBounceOnVisible()
</script>
