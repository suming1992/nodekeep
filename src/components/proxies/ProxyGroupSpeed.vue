<template>
  <div
    class="text-base-content/60 flex shrink-0 items-center gap-2 text-xs whitespace-nowrap tabular-nums"
  >
    <span
      class="flex items-center gap-0.5"
      :title="$t('downloadSpeed')"
    >
      <ArrowDownIcon class="text-success size-3 shrink-0 stroke-2" />
      <span class="sr-only">{{ $t('downloadSpeed') }}</span>
      <span data-group-download>{{ prettyBytesHelper(speed.download) }}/s</span>
    </span>
    <span
      class="flex items-center gap-0.5"
      :title="$t('uploadSpeed')"
    >
      <ArrowUpIcon class="text-info size-3 shrink-0 stroke-2" />
      <span class="sr-only">{{ $t('uploadSpeed') }}</span>
      <span data-group-upload>{{ prettyBytesHelper(speed.upload) }}/s</span>
    </span>
  </div>
</template>

<script setup lang="ts">
import { getSpeedByProxyGroup } from '@/helper/proxy-group-traffic'
import { prettyBytesHelper } from '@/helper/utils'
import { ArrowDownIcon, ArrowUpIcon } from '@heroicons/vue/24/outline'
import { computed } from 'vue'

const props = defineProps<{ name: string }>()
const speed = computed(() => getSpeedByProxyGroup(props.name))
</script>
