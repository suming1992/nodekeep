<template>
  <div
    :class="cardClass"
    :aria-busy="isSelecting || undefined"
    @contextmenu.stop.prevent="handlerLatencyTest"
  >
    <div
      class="w-full flex-1 text-sm"
      :class="truncateProxyName && 'truncate'"
      @mouseenter="checkTruncation"
    >
      <ProxyIcon
        v-if="node?.icon"
        class="-mt-[2px] shrink-0 align-middle"
        :icon="node.icon"
        :fill="active ? 'fill-primary-content' : 'fill-base-content'"
      /><span
        v-if="active"
        class="text-primary-content"
        >{{ node.name }}</span
      ><span
        v-else
        class="text-base-content"
        >{{ node.name }}</span
      >
    </div>

    <div class="flex h-4 w-full items-center justify-between">
      <span
        :class="`truncate text-xs tracking-tight ${active ? 'text-primary-content' : 'text-base-content/60'}`"
        @mouseenter="checkTruncation"
      >
        {{ typeDescription }}
      </span>
      <span
        v-if="isSelecting"
        class="inline-flex shrink-0 items-center gap-1 text-[11px]"
        :class="active ? 'text-primary-content' : 'text-primary'"
      >
        <span class="loading loading-spinner loading-xs" />
        <span>{{ $t('proxyNodeSelecting') }}</span>
      </span>
      <LatencyTag
        v-else-if="can('latencyTest')"
        :class="[
          isSmallCard && 'h-4! w-8! rounded-md!',
          !isSelectable && can('nodeLatencyTest') && 'latency-tag-interactive',
          isBackendSwitching && 'pointer-events-none opacity-60',
          'shrink-0',
        ]"
        :name="node.name"
        :loading="isLatencyTesting"
        :group-name="groupName"
        @click="handlerLatencyTagClick"
      />
    </div>
  </div>
</template>

<script setup lang="ts">
import { can } from '@/assembly/backend'
import {
  getIPv6ByName,
  getTestUrl,
  proxyLatencyTest,
  proxyMap,
  smartWeightsMap,
} from '@/assembly/proxies'
import {
  backendSessionSeq,
  captureUiSession,
  isBackendSwitching,
} from '@/composables/use-backend-session'
import { isProxyGroupSelecting, isProxyNodeSelecting } from '@/composables/use-proxy-selection'
import { PROXY_CARD_SIZE, PROXY_SORT_TYPE } from '@/constant'
import {
  highlightProxyNode,
  highlightedProxyNode,
  scrollNodeIntoViewKey,
} from '@/helper/proxies-scroll'
import { checkTruncation } from '@/helper/tooltip'
import { IPv6test, proxyCardSize, proxySortType, truncateProxyName } from '@/store/settings'
import { computed, inject, nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import LatencyTag from './LatencyTag.vue'
import ProxyIcon from './ProxyIcon.vue'

const { t } = useI18n()
const props = defineProps<{
  name: string
  active?: boolean
  groupName?: string
  selectable?: boolean
}>()

const node = computed(() => proxyMap.value[props.name])
const isSelectable = computed(() => {
  if (props.selectable !== undefined) return props.selectable
  return Boolean(props.groupName && proxyMap.value[props.groupName]?.selectable !== false)
})
const isSelecting = computed(() => isProxyNodeSelecting(props.groupName, props.name))
const isGroupSelecting = computed(() => isProxyGroupSelecting(props.groupName))
const isLatencyTesting = ref(false)
const typeFormatter = (type: string) => {
  type = type.toLowerCase()
  type = type.replace('shadowsocks', 'ss')
  type = type.replace('hysteria', 'hy')
  type = type.replace('wireguard', 'wg')

  return type
}
const isSmallCard = computed(() => proxyCardSize.value === PROXY_CARD_SIZE.SMALL)
const typeDescription = computed(() => {
  const type = typeFormatter(node.value.type)
  const smartUsage = smartWeightsMap.value[props.groupName ?? '']?.[props.name]
  const smartDesc = smartUsage ? t(smartUsage) : ''
  const isV6 = IPv6test.value && getIPv6ByName(node.value.name) ? 'IPv6' : ''
  const isUDP = node.value.udp ? (node.value.xudp ? 'xudp' : 'udp') : ''

  return [type, isUDP, smartDesc, isV6].filter(Boolean).join(isSmallCard.value ? '/' : ' / ')
})

const scrollNodeIntoView = inject(scrollNodeIntoViewKey, null)
const latencyTipAnimationClass = computed(() =>
  highlightedProxyNode.value === props.name ? ['latency-highlight'] : [],
)

const cardClass = computed(() => [
  'relative flex flex-col items-start rounded-md',
  isSelectable.value ? 'cursor-pointer hover:shadow-sm' : 'cursor-default',
  props.active
    ? ['proxy-active-card bg-primary/95', isSelectable.value && 'sm:hover:bg-primary']
    : ['bg-base-200', isSelectable.value && 'sm:hover:bg-base-300/50'],
  isSmallCard.value ? 'gap-1 p-1' : 'gap-2 p-2',
  isSelecting.value && 'ring-2 ring-primary/60',
  (isGroupSelecting.value || isBackendSwitching.value) && 'pointer-events-none',
  isGroupSelecting.value && !isSelecting.value && 'opacity-65',
  latencyTipAnimationClass.value,
])
watch(backendSessionSeq, () => {
  isLatencyTesting.value = false
})

const handlerLatencyTagClick = (e: MouseEvent) => {
  if (!can('nodeLatencyTest')) return
  e.stopPropagation()
  handlerLatencyTest()
}

const handlerLatencyTest = async () => {
  if (isLatencyTesting.value || isBackendSwitching.value || !can('nodeLatencyTest')) return

  const isCurrentSession = captureUiSession()
  isLatencyTesting.value = true
  try {
    await proxyLatencyTest(props.name, getTestUrl(props.groupName))
  } finally {
    if (isCurrentSession()) isLatencyTesting.value = false
  }

  if (!isCurrentSession()) return
  if ([PROXY_SORT_TYPE.LATENCY_ASC, PROXY_SORT_TYPE.LATENCY_DESC].includes(proxySortType.value)) {
    highlightProxyNode(props.name)
    await nextTick()
    if (isCurrentSession()) scrollNodeIntoView?.(props.name)
  }
}
</script>

<style scoped>
.tooltip:before {
  z-index: 20;
}

.latency-tag-interactive {
  cursor: pointer;
}

.latency-highlight::after {
  content: '';
  position: absolute;
  inset: 0;
  border-radius: inherit;
  pointer-events: none;
  background-color: var(--color-info);
  animation: latencyHighlightFade 1.5s ease-out forwards;
}

@keyframes latencyHighlightFade {
  0% {
    opacity: 0.2;
  }
  100% {
    opacity: 0;
  }
}

@media (prefers-reduced-motion: reduce) {
  .latency-highlight::after {
    animation: none;
  }
}
</style>
