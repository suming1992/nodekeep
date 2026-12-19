<template>
  <div
    v-if="isVisibleBackendSwitch"
    class="text-sm"
  >
    <div class="settings-section-label">{{ $t('settingsSectionCurrentBackend') }}</div>
    <div class="settings-grid">
      <SettingItem
        :setting-key="k.backend"
        class="py-3"
      >
        <div class="flex w-full flex-col gap-3">
          <div class="flex items-center gap-2 px-1">
            <div class="indicator">
              <a
                v-if="coreBrand.url"
                class="flex cursor-pointer items-center gap-2 font-semibold"
                :href="coreBrand.url"
                target="_blank"
                rel="noopener noreferrer"
              >
                {{ $t('backend') }}
                <BackendVersion class="text-sm font-normal" />
              </a>
              <div
                v-else
                class="flex items-center gap-2 font-semibold"
              >
                {{ $t('backend') }}
                <BackendVersion class="text-sm font-normal" />
              </div>
            </div>
          </div>
          <BackendSwitch />
        </div>
      </SettingItem>
    </div>
  </div>
</template>

<script setup lang="ts">
import { coreBrand } from '@/assembly/version'
import BackendVersion from '@/components/common/BackendVersion.vue'
import BackendSwitch from '@/components/settings/backend/BackendSwitch.vue'
import SettingItem from '@/components/settings/SettingItem.vue'
import { useIsSettingVisible } from '@/composables/use-setting-visibility'
import { BACKEND_ITEM_KEYS } from '@/config/settings-items'

const k = BACKEND_ITEM_KEYS
const isVisibleBackendSwitch = useIsSettingVisible(k.backend)
</script>
