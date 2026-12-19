import { can } from '@/assembly/backend'
import { allProxiesLatencyTest } from '@/assembly/proxies'
import {
  activeBackendStatus,
  backendSessionSeq,
  captureUiSession,
  isBackendSwitching,
} from '@/composables/use-backend-session'
import { useCtrlsBar } from '@/composables/use-ctrls-bar'
import { PROXY_SORT_TYPE, ROUTE_NAME, SETTINGS_MENU_KEY } from '@/constant'
import { renderProxiesPageItems } from '@/helper/proxies'
import { isProxyNodeSearchMode, toggleProxySearchMode } from '@/helper/proxy-search'
import { getLabelFromBackend, getMinCardWidth, isMiddleScreen } from '@/helper/utils'
import { proxiesFilter } from '@/store/proxies'
import { isProxyFolderModeActive } from '@/store/proxy-folders'
import {
  automaticDisconnection,
  collapseGroupMap,
  disableProxiesPageTextSelect,
  displayFinalOutbound,
  hideUnavailableProxies,
  manageHiddenGroup,
  minProxyCardWidth,
  proxyCardSize,
  proxySortType,
  twoColumnProxyGroup,
} from '@/store/settings'
import { activeBackend, openBackendManager } from '@/store/setup'
import {
  BoltIcon,
  ChevronDownIcon,
  ChevronUpDownIcon,
  ChevronUpIcon,
  GlobeAltIcon,
  RectangleGroupIcon,
  WrenchScrewdriverIcon,
} from '@heroicons/vue/24/outline'
import { computed, defineComponent, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import BackendStatusDot from '../common/BackendStatusDot.vue'
import BackendVersion from '../common/BackendVersion.vue'
import CtrlsBar from '../common/CtrlsBar.vue'
import DialogWrapper from '../common/DialogWrapper.vue'
import SelectInput from '../common/SelectInput.vue'
import TextInput from '../common/TextInput.vue'

export default defineComponent({
  name: 'ProxiesCtrl',
  setup() {
    const { t } = useI18n()
    const router = useRouter()
    const isAllLatencyTesting = ref(false)
    const settingsModel = ref(false)
    const { isLargeCtrlsBar } = useCtrlsBar()
    watch(backendSessionSeq, () => {
      isAllLatencyTesting.value = false
    })

    const foldersUiVisible = computed(() => isProxyFolderModeActive.value)

    const handlerClickLatencyTestAll = async () => {
      if (isAllLatencyTesting.value || isBackendSwitching.value || !can('latencyTest')) return
      const isCurrentSession = captureUiSession()
      isAllLatencyTesting.value = true
      try {
        await allProxiesLatencyTest()
      } finally {
        if (isCurrentSession()) isAllLatencyTesting.value = false
      }
    }

    const hasNotCollapsed = computed(() => {
      return renderProxiesPageItems.value.some((name) => collapseGroupMap.value[name])
    })

    const handlerClickToggleCollapse = () => {
      collapseGroupMap.value = Object.fromEntries(
        renderProxiesPageItems.value.map((name) => [name, !hasNotCollapsed.value]),
      )
    }

    const handlerResetProxyCardWidth = () => {
      minProxyCardWidth.value = getMinCardWidth(proxyCardSize.value)
    }

    return () => {
      const sort = (
        <SelectInput
          class={['select select-sm']}
          modelValue={proxySortType.value}
          onUpdate:modelValue={(value) => (proxySortType.value = value as PROXY_SORT_TYPE)}
          options={Object.values(PROXY_SORT_TYPE).map((value) => ({
            value,
            label: t(value),
          }))}
        />
      )

      const latencyTestAll = can('latencyTest') && (
        <button
          class="btn btn-circle btn-sm"
          disabled={isBackendSwitching.value || isAllLatencyTesting.value}
          onClick={handlerClickLatencyTestAll}
        >
          {isAllLatencyTesting.value ? (
            <span class="loading loading-spinner loading-sm"></span>
          ) : (
            <BoltIcon class="h-4 w-4" />
          )}
        </button>
      )
      const mobileBackendSwitch = isMiddleScreen.value && activeBackend.value && (
        <button
          type="button"
          class={[
            'btn btn-sm bg-base-200/80 border-base-border min-w-0 flex-nowrap gap-1.5 px-2.5 font-normal',
            'max-w-[60%]',
          ]}
          aria-label={t('backendSwitchAction')}
          onClick={() => openBackendManager({ mode: 'list' })}
        >
          <BackendStatusDot
            status={activeBackendStatus.value}
            showLatency={false}
          />
          <span class="min-w-0 truncate text-xs font-medium">
            {getLabelFromBackend(activeBackend.value)}
          </span>
          <ChevronUpDownIcon class="h-3.5 w-3.5 shrink-0 opacity-50" />
        </button>
      )

      const toggleCollapseAll = (
        <button
          class={['btn btn-circle btn-sm', twoColumnProxyGroup.value && 'max-sm:hidden']}
          onClick={handlerClickToggleCollapse}
        >
          {hasNotCollapsed.value ? (
            <ChevronUpIcon class="h-4 w-4" />
          ) : (
            <ChevronDownIcon class="h-4 w-4" />
          )}
        </button>
      )

      const searchPlaceholder = isProxyNodeSearchMode.value
        ? `${t('searchProxyNode')} | Regex`
        : `${t('searchProxyGroup')} | Regex`
      const searchInput = (
        <div class={['relative w-32 flex-1', isLargeCtrlsBar.value && 'max-w-80']}>
          <button
            class="btn btn-circle btn-ghost btn-xs absolute top-1/2 left-1 z-20 h-6 min-h-6 w-6 -translate-y-1/2 p-0"
            title={
              isProxyNodeSearchMode.value ? t('proxySearchModeGlobal') : t('proxySearchModeGroup')
            }
            onClick={toggleProxySearchMode}
          >
            {isProxyNodeSearchMode.value ? (
              <GlobeAltIcon class="h-3.5 w-3.5" />
            ) : (
              <RectangleGroupIcon class="h-3.5 w-3.5" />
            )}
          </button>
          <TextInput
            v-model={proxiesFilter.value}
            placeholder={searchPlaceholder}
            clearable={true}
            class="w-full pl-7"
          />
        </div>
      )

      const settingsModal = (
        <>
          <button
            class="btn btn-circle btn-sm"
            onClick={() => (settingsModel.value = true)}
          >
            <WrenchScrewdriverIcon class="h-4 w-4" />
          </button>
          <DialogWrapper
            v-model={settingsModel.value}
            title={t('proxySettings')}
          >
            <div class="flex flex-col gap-3 text-sm">
              <div class="settings-grid">
                <div class="setting-item">
                  <div class="setting-item-label">{t('sortBy')}</div>
                  {sort}
                </div>
                <div class="setting-item">
                  <div class="setting-item-label">{t('unavailableProxy')}</div>
                  <input
                    type="checkbox"
                    class="toggle"
                    v-model={hideUnavailableProxies.value}
                  />
                </div>
                <div class="setting-item">
                  <div class="setting-item-label">{t('manageHiddenGroup')}</div>
                  <input
                    class="toggle"
                    type="checkbox"
                    v-model={manageHiddenGroup.value}
                  />
                </div>
                {can('connectionsClose') && (
                  <div class="setting-item">
                    <div class="setting-item-label">{t('automaticDisconnection')}</div>
                    <input
                      class="toggle"
                      type="checkbox"
                      v-model={automaticDisconnection.value}
                    />
                  </div>
                )}
                <div class="setting-item">
                  <div class="setting-item-label">{t('displayFinalOutbound')}</div>
                  <input
                    class="toggle"
                    type="checkbox"
                    v-model={displayFinalOutbound.value}
                  />
                </div>
                <div class="setting-item">
                  <div class="setting-item-label">{t('disableProxiesPageTextSelect')}</div>
                  <input
                    class="toggle"
                    type="checkbox"
                    v-model={disableProxiesPageTextSelect.value}
                  />
                </div>
                <div class="setting-item">
                  <div class="setting-item-label">{t('minProxyCardWidth')}</div>
                  <div class="join">
                    <input
                      class="input input-sm join-item w-20"
                      type="number"
                      v-model={minProxyCardWidth.value}
                    />
                    <button
                      class="btn join-item btn-sm"
                      onClick={handlerResetProxyCardWidth}
                    >
                      {t('reset')}
                    </button>
                  </div>
                </div>
              </div>
              <button
                class="btn btn-block"
                onClick={() => {
                  settingsModel.value = false
                  router.push({
                    name: ROUTE_NAME.settings,
                    query: { section: SETTINGS_MENU_KEY.proxies },
                  })
                }}
              >
                {t('moreSettings')}
              </button>
            </div>
          </DialogWrapper>
        </>
      )

      const content = !isLargeCtrlsBar.value ? (
        <div class="flex flex-col gap-2 p-2">
          {mobileBackendSwitch && (
            <div class="flex items-center gap-2">
              {mobileBackendSwitch}
              <BackendVersion class="ml-auto min-w-0 text-xs" />
            </div>
          )}
          <div class="flex w-full gap-2">
            {searchInput}
            {settingsModal}
            {toggleCollapseAll}
            {latencyTestAll}
          </div>
        </div>
      ) : (
        <div class="flex gap-2 p-2">
          <div class="flex flex-1">{searchInput}</div>
          {settingsModal}
          {toggleCollapseAll}
          {latencyTestAll}
        </div>
      )

      return <CtrlsBar solid={foldersUiVisible.value}>{content}</CtrlsBar>
    }
  },
})
