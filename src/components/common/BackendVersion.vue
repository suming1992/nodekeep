<template>
  <div class="flex items-center gap-1 overflow-hidden">
    <img
      v-if="coreBrand.logo"
      :src="coreBrand.logo"
      alt=""
      class="h-4 w-4 shrink-0 rounded-xs"
    />
    <span
      v-if="version"
      class="text-base-content/60 truncate"
      @mouseenter="checkTruncation"
    >
      {{ version }}
    </span>
    <span
      v-if="singboxApiVersion !== undefined"
      class="badge badge-ghost badge-xs text-base-content/70 shrink-0 tabular-nums"
      :title="$t('singboxApiVersionLabel', { version: singboxApiVersion })"
    >
      API v{{ singboxApiVersion }}
    </span>
  </div>
</template>

<script setup lang="ts">
import { coreBrand, singboxApiVersion, version } from '@/assembly/version'
import { checkTruncation } from '@/helper/tooltip'
</script>
