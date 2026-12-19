<template>
  <div :class="compact ? 'flex-none' : 'w-full'">
    <button
      v-if="compact"
      ref="triggerRef"
      class="btn btn-circle btn-sm"
      :aria-label="$t('backend')"
      @click="toggle"
      @mouseenter="showLabelTip"
    >
      <ServerIcon class="h-5 w-5" />
    </button>

    <button
      v-else
      ref="triggerRef"
      class="btn btn-sm w-full flex-nowrap justify-between font-normal"
      @click="toggle"
    >
      <template v-if="activeBackend">
        <BackendStatusDot
          :status="activeState.status"
          :show-latency="false"
        />
        <span class="min-w-0 flex-1 truncate text-left">
          {{ getLabelFromBackend(activeBackend) }}
        </span>
      </template>
      <span
        v-else
        class="min-w-0 flex-1 truncate text-left"
      >
        {{ $t('noBackendYet') }}
      </span>
      <ChevronUpDownIcon class="h-4 w-4 flex-none opacity-50" />
    </button>

    <Teleport
      to="#app-content"
      v-if="isReady"
    >
      <Transition name="backend-switch">
        <div
          v-if="isOpen"
          ref="panelRef"
          class="border-base-border bg-base-100 overlay-glass fixed z-[998] flex flex-col gap-1 overflow-hidden rounded-lg border p-1 shadow-lg backdrop-blur-sm"
          :style="panelStyle"
        >
          <div
            v-if="backendList.length"
            class="flex min-h-0 flex-col gap-1 overflow-y-auto"
          >
            <button
              v-for="backend in backendList"
              :key="backend.uuid"
              class="flex items-center gap-2 rounded-md px-2 py-1.5 text-left transition-colors"
              :class="backend.uuid === activeUuid ? 'bg-primary/10' : 'hover:bg-base-200'"
              @click="switchTo(backend.uuid)"
            >
              <BackendStatusDot
                :status="stateOf(backend.uuid).status"
                :show-latency="false"
              />
              <span class="min-w-0 flex-1 truncate text-sm">
                {{ getLabelFromBackend(backend) }}
              </span>
              <span class="badge badge-ghost badge-xs text-base-content/55 flex-none">
                {{ $t('singboxApi') }}
              </span>
              <span
                v-if="stateOf(backend.uuid).status === 'online'"
                class="text-base-content/50 flex-none text-xs tabular-nums"
              >
                {{ stateOf(backend.uuid).latency }} ms
              </span>
            </button>
          </div>

          <div
            v-if="backendList.length"
            class="bg-base-content/10 mx-1 h-px flex-none"
          ></div>

          <button
            class="hover:bg-base-200 flex flex-none items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm transition-colors"
            @click="manage"
          >
            <Cog6ToothIcon class="h-4 w-4 flex-none opacity-60" />
            {{ backendList.length ? $t('manageBackends') : $t('addBackend') }}
          </button>
        </div>
      </Transition>
    </Teleport>
  </div>
</template>

<script setup lang="ts">
import BackendStatusDot from '@/components/common/BackendStatusDot.vue'
import { useBackendListProbe } from '@/composables/use-backend-list-probe'
import { useTooltip } from '@/composables/use-tooltip'
import { getLabelFromBackend } from '@/helper/utils'
import {
  activeBackend,
  activeUuid,
  backendList,
  openBackendManager,
  setActiveBackend,
} from '@/store/setup'
import { ChevronUpDownIcon, Cog6ToothIcon, ServerIcon } from '@heroicons/vue/24/outline'
import { computed, onBeforeUnmount, onMounted, ref, type CSSProperties } from 'vue'

const GAP = 4
const MIN_WIDTH = 224
const VIEWPORT_PADDING = 8

withDefaults(
  defineProps<{
    compact?: boolean
  }>(),
  { compact: false },
)

const triggerRef = ref<HTMLButtonElement>()
const panelRef = ref<HTMLDivElement>()
const isOpen = ref(false)
const panelStyle = ref<CSSProperties>({})

const isReady = ref(false)

const { stateOf } = useBackendListProbe(isOpen)

const activeState = computed(() => stateOf.value(activeUuid.value || ''))

const { showTip } = useTooltip()

const showLabelTip = (event: MouseEvent) => {
  if (!activeBackend.value) return
  showTip(event, getLabelFromBackend(activeBackend.value), { placement: 'right' })
}

const updatePosition = () => {
  const trigger = triggerRef.value

  if (!trigger) return

  const rect = trigger.getBoundingClientRect()
  const width = Math.max(rect.width, MIN_WIDTH)
  const left = Math.min(
    Math.max(rect.left, VIEWPORT_PADDING),
    window.innerWidth - width - VIEWPORT_PADDING,
  )
  const spaceBelow = window.innerHeight - rect.bottom - GAP - VIEWPORT_PADDING
  const spaceAbove = rect.top - GAP - VIEWPORT_PADDING

  const dropUp = spaceBelow < 160 && spaceAbove > spaceBelow

  panelStyle.value = {
    left: `${left}px`,
    width: `${width}px`,
    maxHeight: `${Math.max(dropUp ? spaceAbove : spaceBelow, 120)}px`,
    ...(dropUp
      ? { bottom: `${window.innerHeight - rect.top + GAP}px` }
      : { top: `${rect.bottom + GAP}px` }),
  }
}

const handlePointerDown = (event: PointerEvent) => {
  const target = event.target as Node | null
  if (!target || triggerRef.value?.contains(target) || panelRef.value?.contains(target)) return
  close()
}

const handleKeydown = (event: KeyboardEvent) => {
  if (event.key === 'Escape') close()
}

const listen = (add: boolean) => {
  const fn = add ? window.addEventListener : window.removeEventListener

  fn('scroll', updatePosition, true)
  fn('resize', updatePosition)
  fn('pointerdown', handlePointerDown as EventListener, true)
  fn('keydown', handleKeydown as EventListener)
}

function close() {
  if (!isOpen.value) return

  isOpen.value = false
  listen(false)
}

const open = () => {
  updatePosition()
  isOpen.value = true
  listen(true)
}

const toggle = () => (isOpen.value ? close() : open())

const switchTo = (uuid: string) => {
  setActiveBackend(uuid)
  close()
}

const manage = () => {
  openBackendManager(backendList.value.length ? { mode: 'list' } : { mode: 'create' })
  close()
}

onMounted(() => {
  isReady.value = true
})

onBeforeUnmount(() => listen(false))
</script>

<style scoped>
.backend-switch-enter-active,
.backend-switch-leave-active {
  transition:
    opacity 0.15s ease,
    transform 0.15s cubic-bezier(0.32, 0.72, 0, 1);
}

.backend-switch-enter-from,
.backend-switch-leave-to {
  opacity: 0;
  transform: scale(0.97);
}

@media (prefers-reduced-motion: reduce) {
  .backend-switch-enter-active,
  .backend-switch-leave-active {
    transition: opacity 0.15s ease;
  }

  .backend-switch-enter-from,
  .backend-switch-leave-to {
    transform: none;
  }
}
</style>
