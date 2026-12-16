<template>
  <TimeSeriesChart
    v-if="trafficAvailable"
    :title="$t('traffic')"
    :data="chartsData"
    :label-formatter="labelFormatter"
    :tooltip-formatter="tooltipFormatter"
    :y-axis-floor="60 * 1000"
    :window-seconds="timeSaved"
  />
  <div
    v-else
    class="flex flex-col overflow-hidden"
    data-page-swipe-ignore
    data-traffic-unavailable="true"
  >
    <div class="flex min-w-0 items-center gap-2 px-3 pt-2 pb-0.5">
      <span class="text-base-content/70 min-w-0 flex-1 truncate text-[11px] leading-4 font-medium">
        {{ $t('traffic') }}
      </span>
    </div>
    <div
      class="text-base-content/45 flex min-h-0 flex-1 items-center justify-center px-3 text-center text-xs"
      :title="$t('trafficUnavailableTip')"
    >
      {{ $t('trafficUnavailable') }}
    </div>
  </div>
</template>

<script setup lang="ts">
import {
  downloadSpeedHistory,
  timeSaved,
  trafficAvailable,
  uploadSpeedHistory,
} from '@/assembly/overview'
import TimeSeriesChart from '@/components/charts/TimeSeriesChart.vue'
import { formatHistoryTooltipParam } from '@/components/charts/chart-tooltip'
import type { ChartTooltipParam } from '@/components/charts/chart-types'
import { prettyBytesHelper } from '@/helper/utils'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

const { t } = useI18n()
const chartsData = computed(() => {
  return [
    {
      name: t('ulSpeed'),
      data: uploadSpeedHistory.value,
    },
    {
      name: t('dlSpeed'),
      data: downloadSpeedHistory.value,
    },
  ]
})

const labelFormatter = (value: number) => {
  return `${prettyBytesHelper(value, {
    maximumFractionDigits: 0,
    binary: false,
  })}/s`
}
const tooltipFormatter = (value: ChartTooltipParam[]) => {
  return value
    .map((item) => formatHistoryTooltipParam(item, { binary: false, suffix: '/s' }))
    .join('')
}
</script>
