import { ROUTE_NAME, SETTINGS_MENU_KEY } from '@/constant'
import { visibleSectionKeys } from '@/helper/settings-section'
import { isMiddleScreen } from '@/helper/utils'
import { computed, ref, watch } from 'vue'
import { useRoute, useRouter, type LocationQueryValue } from 'vue-router'

type SettingsQuery = Record<string, LocationQueryValue | LocationQueryValue[] | undefined>

const enteredFromMobileIndex = ref(false)
let enterSectionSeq = 0

export const useSettingsSection = () => {
  const route = useRoute()
  const router = useRouter()

  const sectionKey = computed(() => {
    const value = route.query.section
    if (typeof value !== 'string') return undefined
    return visibleSectionKeys.value.find((key) => key === value)
  })

  const isSettingsSubPage = computed(() => isMiddleScreen.value && Boolean(sectionKey.value))

  watch(
    () => [route.name, route.query.section] as const,
    ([name, section]) => {
      if (name !== ROUTE_NAME.settings || !section) {
        enterSectionSeq++
        enteredFromMobileIndex.value = false
      }
    },
  )

  const enterSection = async (key: SETTINGS_MENU_KEY, settingKey?: string) => {
    const seq = ++enterSectionSeq
    const fromMobileIndex = isMiddleScreen.value && !sectionKey.value
    const query: SettingsQuery = { ...route.query, section: key }

    delete query.scrollTo
    if (settingKey) query.setting = settingKey
    else delete query.setting

    if (!isMiddleScreen.value) {
      enteredFromMobileIndex.value = false
      await router.replace({ query })
      return
    }

    const failure = await router.push({ query })
    if (
      !failure &&
      seq === enterSectionSeq &&
      fromMobileIndex &&
      isMiddleScreen.value &&
      route.name === ROUTE_NAME.settings &&
      route.query.section === key
    ) {
      enteredFromMobileIndex.value = true
    }
  }

  const exitSection = async () => {
    enterSectionSeq++
    if (enteredFromMobileIndex.value) {
      enteredFromMobileIndex.value = false
      router.back()
      return
    }

    const query: SettingsQuery = { ...route.query }

    delete query.section
    delete query.setting
    delete query.scrollTo
    await router.replace({ query })
  }

  return {
    sectionKey,
    isSettingsSubPage,
    enterSection,
    exitSection,
    enteredFromMobileIndex,
  }
}
