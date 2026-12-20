<template>
  <LogCardRenderer
    :log="log"
    :filter="logFilter"
  >
    <div class="hover:bg-base-200/40 flex flex-col gap-1 px-3 py-2.5 text-sm transition-colors">
      <div class="flex items-center gap-2">
        <span
          class="text-base-content/40 text-xs tabular-nums"
          :style="seqStyle"
        >
          {{ seqWithPadding }}
        </span>
        <span
          class="text-[11px] tracking-wide uppercase"
          :class="colorMapForType[log.type]"
        >
          <HighlightText
            :text="log.type"
            :filter="logFilter"
          />
        </span>
        <div class="flex-1"></div>
        <span class="text-base-content/40 text-xs tabular-nums">
          <HighlightText
            :text="log.time"
            :filter="logFilter"
          />
        </span>
      </div>
      <div class="w-full leading-snug break-words">
        <HighlightText
          :text="log.payload"
          :filter="logFilter"
        />
      </div>
    </div>
  </LogCardRenderer>
</template>

<script lang="ts">
import { LOG_LEVEL } from '@/constant'

// 模块级常量：所有卡片实例共享，避免每张卡片重建映射对象
const colorMapForType: Record<string, string> = {
  [LOG_LEVEL.Trace]: 'text-success',
  [LOG_LEVEL.Debug]: 'text-accent',
  [LOG_LEVEL.Info]: 'text-info',
  [LOG_LEVEL.Warning]: 'text-warning',
  [LOG_LEVEL.Error]: 'text-error',
  [LOG_LEVEL.Fatal]: 'text-error',
  [LOG_LEVEL.Panic]: 'text-error',
}
</script>

<script setup lang="ts">
import { LogCardRenderer } from './log-card-renderer'
import HighlightText from '@/components/common/HighlightText.vue'
import { useBounceOnVisible } from '@/composables/use-bounce-on-visible'
import { logFilter } from '@/store/logs'
import type { LogWithSeq } from '@/types'
import { computed } from 'vue'

const props = defineProps<{
  log: LogWithSeq
}>()

// WASM 渲染成功时 Vue 回退模板不会求值，这些 computed 也就不会计算
const seqWithPadding = computed(() => props.log.seq.toString().padStart(2, '0'))
const seqStyle = computed(() => ({ minWidth: `${(seqWithPadding.value.length + 1) * 0.62}em` }))

useBounceOnVisible()
</script>
