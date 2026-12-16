import { useCurrentElement, useResizeObserver } from '@vueuse/core'
import { computed, onBeforeUnmount, onMounted, ref, toValue, type MaybeRefOrGetter } from 'vue'

export function useCtrlsBar(width: MaybeRefOrGetter<number> = 720) {
  const element = useCurrentElement<HTMLElement>()
  const ctrlsBarWidth = ref(typeof window !== 'undefined' ? window.innerWidth : 0)
  let frame = 0

  const syncWidth = () => {
    const el = element.value
    if (!el) return

    const next = Math.round(el.getBoundingClientRect().width)
    if (next > 0 && next !== ctrlsBarWidth.value) {
      ctrlsBarWidth.value = next
    }
  }

  onMounted(syncWidth)
  useResizeObserver(element, () => {
    if (frame) return
    frame = requestAnimationFrame(() => {
      frame = 0
      syncWidth()
    })
  })
  onBeforeUnmount(() => {
    if (frame) cancelAnimationFrame(frame)
  })

  const isLargeCtrlsBar = computed(() => {
    return ctrlsBarWidth.value > toValue(width)
  })

  return {
    isLargeCtrlsBar,
  }
}
