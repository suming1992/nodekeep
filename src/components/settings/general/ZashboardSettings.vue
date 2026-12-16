<template>
  <div class="relative flex flex-col text-sm">
    <div class="flex items-center gap-2.5 px-1">
      <img
        :src="brandIconUrl"
        alt=""
        aria-hidden="true"
        class="h-7 w-7 shrink-0 rounded-lg"
      />
      <div class="min-w-0">
        <div class="indicator">
          <span
            v-if="isUIUpdateAvailable"
            class="indicator-item top-1 -right-1 flex"
          >
            <span class="bg-secondary absolute h-2 w-2 animate-ping rounded-full"></span>
            <span class="bg-secondary h-2 w-2 rounded-full"></span>
          </span>
          <a
            :href="repoUrl"
            target="_blank"
            rel="noopener noreferrer"
            class="inline-flex flex-wrap items-baseline gap-x-1.5 text-lg leading-tight font-semibold"
          >
            <span>{{ BRAND.name }}</span>
            <span class="text-sm font-normal opacity-50">
              {{ zashboardVersion }}
              <span
                v-if="commitId"
                class="text-xs"
              >
                {{ commitId }}
              </span>
            </span>
          </a>
        </div>
        <div class="text-base-content/60 flex flex-wrap items-center gap-x-1.5 text-xs">
          <span>{{ BRAND.tagline }}</span>
          <span aria-hidden="true">·</span>
          <a
            :href="BRAND.homepage"
            target="_blank"
            rel="noopener noreferrer"
            class="hover:text-base-content underline-offset-2 transition-colors hover:underline"
          >
            {{ homepageHost }}
          </a>
        </div>
      </div>
    </div>

    <StyleSettings />
    <GeneralSettings />
  </div>
</template>

<script setup lang="ts">
import { isUIUpdateAvailable, zashboardVersion } from '@/assembly/version'
import { BRAND } from '@/config/brand'
import GeneralSettings from './GeneralSettings.vue'
import StyleSettings from './StyleSettings.vue'

const commitId = __COMMIT_ID__
const brandIconUrl = `${import.meta.env.BASE_URL}icon.svg`
const repoUrl = `https://github.com/${BRAND.repo}`
const homepageHost = new URL(BRAND.homepage).host
</script>
