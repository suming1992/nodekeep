<template>
  <div class="bg-base-150 grid w-full grid-cols-2 gap-x-3 gap-y-4 rounded-[10px] px-3.5 py-4">
    <div
      v-for="item in sidebarStatGrid"
      :key="item.key"
      class="flex min-w-0 flex-col gap-2"
      :data-stat-key="item.key"
      :data-traffic-unavailable="isTrafficUnavailable(item.key) || undefined"
    >
      <span
        class="text-base-content/60 min-w-0 truncate text-[11px] leading-none"
        @mouseenter="checkTruncation"
        >{{ $t(item.label) }}</span
      >
      <span
        v-if="isTrafficUnavailable(item.key)"
        class="text-base-content/45 truncate text-sm leading-none"
        :title="$t('trafficUnavailableTip')"
      >
        {{ $t('trafficUnavailable') }}
      </span>
      <span
        v-else
        class="text-base-content/85 truncate text-sm leading-none tabular-nums"
      >
        {{ item.value }}{{ item.unit ? ` ${item.unit}` : '' }}
      </span>
    </div>
  </div>
</template>

<script setup lang="ts">
import { trafficAvailable } from '@/assembly/overview'
import { sidebarStatGrid } from '@/helper/sidebar-stats'
import { checkTruncation } from '@/helper/tooltip'

const TRAFFIC_STAT_KEYS = new Set(['download', 'upload', 'dlSpeed', 'ulSpeed'])
const isTrafficUnavailable = (key: string) => !trafficAvailable.value && TRAFFIC_STAT_KEYS.has(key)
</script>
