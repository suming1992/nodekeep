<template>
  <div
    :class="
      isLogTable
        ? 'relative flex size-full flex-col overflow-hidden'
        : 'relative size-full overflow-x-hidden'
    "
    :style="isLogTable ? padding : undefined"
  >
    <template v-if="isLogTable">
      <LogsCtrl />
      <LogsTable :logs="renderLogs" />
    </template>
    <VirtualScroller
      v-else
      :data="renderLogs"
      :size="44"
    >
      <template v-slot:before>
        <LogsCtrl />
      </template>
      <template v-slot="{ item }: { item: LogWithSeq }">
        <LogsCard :log="item" />
      </template>
    </VirtualScroller>
  </div>
</template>

<script setup lang="ts">
import { logs } from '@/assembly/logs'
import VirtualScroller from '@/components/common/VirtualScroller.vue'
import LogsCtrl from '@/components/controls/LogsCtrl.tsx'
import LogsCard from '@/components/logs/LogsCard.vue'
import { provideLogCardRenderer } from '@/components/logs/log-card-renderer'
import LogsTable from '@/components/logs/LogsTable.vue'
import { usePaddingForViews } from '@/composables/use-padding-for-views'
import { LIST_DISPLAY_STYLE } from '@/constant'
import { filterLogsByType } from '@/helper/log-wasm-bridge'
import { toSearchRegex } from '@/helper/search'
import { logFilter, logFilterEnabled, logFilterRegex, logTypeFilter } from '@/store/logs'
import { logDisplayStyle } from '@/store/settings'
import type { LogWithSeq } from '@/types'
import { computed } from 'vue'

const isLogTable = computed(() => logDisplayStyle.value === LIST_DISPLAY_STYLE.TABLE)
// 卡片与表格共用同一 WASM 实例与线性内存（筛选、统计、导出也走它），离页释放，异常回退原 Vue/TS
provideLogCardRenderer(() => true)
const { padding } = usePaddingForViews({
  offsetTop: 0,
  offsetBottom: 0,
})

// 类型/级别筛选走 WASM 索引（不可用时回退原 TS），正则搜索与隐藏保留在 JS，并合并为一次遍历。
// 无任何筛选时直接复用 logs 数组，不做拷贝。
const renderLogs = computed(() => {
  const typed = filterLogsByType(logs.value, logTypeFilter.value)
  const searchRegex = logFilter.value ? toSearchRegex(logFilter.value) : null
  const hideRegex =
    logFilterEnabled.value && logFilterRegex.value ? toSearchRegex(logFilterRegex.value) : null

  if (!searchRegex && !hideRegex) return typed

  return typed.filter((log) => {
    const fields = [log.payload, log.time, log.type]
    if (searchRegex && !searchRegex.testAny(fields)) return false
    return !hideRegex?.testAny(fields)
  })
})
</script>
