import { can } from '@/assembly/backend'
import { configs, updateConfigs } from '@/assembly/config'
import {
  allProxiesLatencyTest,
  fetchProxies,
  hasSmartGroup,
  proxyGroupList,
  proxyProviederList,
  updateProxyProvider,
} from '@/assembly/proxies'
import {
  activeBackendStatus,
  backendSessionSeq,
  captureUiSession,
  isBackendSwitching,
} from '@/composables/use-backend-session'
import { useCtrlsBar } from '@/composables/use-ctrls-bar'
import { PROXY_SORT_TYPE, PROXY_TAB_TYPE, ROUTE_NAME, SETTINGS_MENU_KEY } from '@/constant'
import { renderProxiesPageItems } from '@/helper/proxies'
import { isProxyNodeSearchMode, toggleProxySearchMode } from '@/helper/proxy-search'
import { notifyRequestError } from '@/helper/request-error'
import { getLabelFromBackend, getMinCardWidth, isMiddleScreen } from '@/helper/utils'
import { proxiesFilter, proxiesTabShow } from '@/store/proxies'
import { isProxyFolderModeActive } from '@/store/proxy-folders'
import {
  automaticDisconnection,
  collapseGroupMap,
  disableProxiesPageTextSelect,
  displayFinalOutbound,
  groupProxiesByProvider,
  hideUnavailableProxies,
  manageHiddenGroup,
  minProxyCardWidth,
  proxyCardSize,
  proxySortType,
  twoColumnProxyGroup,
  useSmartGroupSort,
} from '@/store/settings'
import { activeBackend, openBackendManager } from '@/store/setup'
import {
  ArrowPathIcon,
  BoltIcon,
  ChevronDownIcon,
  ChevronUpDownIcon,
  ChevronUpIcon,
  GlobeAltIcon,
  RectangleGroupIcon,
  RectangleStackIcon,
  WrenchScrewdriverIcon,
} from '@heroicons/vue/24/outline'
import { every } from 'lodash'
import { computed, defineComponent, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import BackendStatusDot from '../common/BackendStatusDot.vue'
import BackendVersion from '../common/BackendVersion.vue'
import CtrlsBar from '../common/CtrlsBar.vue'
import DialogWrapper from '../common/DialogWrapper.vue'
import SegmentedControl from '../common/SegmentedControl.vue'
import SelectInput from '../common/SelectInput.vue'
import TextInput from '../common/TextInput.vue'
import DaeEntryModal from '../proxies/DaeEntryModal.vue'

export default defineComponent({
  name: 'ProxiesCtrl',
  setup() {
    const { t } = useI18n()
    const router = useRouter()
    const isUpgrading = ref(false)
    const isAllLatencyTesting = ref(false)
    const settingsModel = ref(false)
    const entryManagerModel = ref(false)
    const { isLargeCtrlsBar } = useCtrlsBar()
    watch(backendSessionSeq, () => {
      isUpgrading.value = false
      isAllLatencyTesting.value = false
      entryManagerModel.value = false
    })

    const handlerClickUpdateAllProviders = async () => {
      if (isUpgrading.value || isBackendSwitching.value || !can('proxyProviderUpdate')) return
      const isCurrentSession = captureUiSession()
      isUpgrading.value = true
      try {
        await Promise.all(
          proxyProviederList.value.map((provider) => updateProxyProvider(provider.name)),
        )
        if (isCurrentSession()) await fetchProxies()
      } catch (error) {
        if (isCurrentSession()) {
          notifyRequestError(error)
          await fetchProxies().catch(() => {})
        }
      } finally {
        if (isCurrentSession()) isUpgrading.value = false
      }
    }

    const hasProviders = computed(() => {
      return proxyProviederList.value.length > 0
    })

    const foldersUiVisible = computed(
      () => isProxyFolderModeActive.value && proxiesTabShow.value === PROXY_TAB_TYPE.PROXIES,
    )

    const defaultModes = ['direct', 'rule', 'global']
    const modeList = computed(() => {
      const config = configs.value
      if (!config) return []

      const explicitModes = Array.isArray(config['mode-list'])
        ? config['mode-list']
        : Array.isArray(config.modes)
          ? config.modes
          : undefined

      if (explicitModes !== undefined) {
        return explicitModes.filter(
          (mode): mode is string => typeof mode === 'string' && mode.trim().length > 0,
        )
      }

      const currentMode = typeof config.mode === 'string' ? config.mode.trim() : ''
      if (!currentMode || !can('defaultModes')) return []

      return defaultModes.some((mode) => mode.toLowerCase() === currentMode.toLowerCase())
        ? defaultModes.map((mode) =>
            mode.toLowerCase() === currentMode.toLowerCase() ? currentMode : mode,
          )
        : [currentMode, ...defaultModes]
    })
    const needTranslateModes = computed(() => {
      return every(modeList.value, (mode) => defaultModes.includes(mode.toLowerCase()))
    })

    const handlerModeChange = (mode: string) => {
      if (isBackendSwitching.value || !can('modeSwitch') || !modeList.value.includes(mode)) return
      updateConfigs({ mode }).catch((error) => notifyRequestError(error))
    }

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

    const tabsWithNumbers = computed(() => {
      return Object.values(PROXY_TAB_TYPE).map((type) => {
        return {
          type,
          count:
            type === PROXY_TAB_TYPE.PROXIES
              ? proxyGroupList.value.length
              : proxyProviederList.value.length,
        }
      })
    })
    return () => {
      const tabs = (
        <SegmentedControl
          modelValue={proxiesTabShow.value}
          onUpdate:modelValue={(value) => (proxiesTabShow.value = value as PROXY_TAB_TYPE)}
          options={tabsWithNumbers.value.map(({ type, count }) => ({
            value: type,
            label: t(type),
            count,
          }))}
        />
      )
      const manageEntriesIcon = (can('entryManage') || can('groupConfigPatch')) && (
        <>
          <button
            class="btn btn-circle btn-sm"
            title={t('daeEntries')}
            onClick={() => (entryManagerModel.value = true)}
          >
            <RectangleStackIcon class="h-4 w-4" />
          </button>
          <DaeEntryModal v-model={entryManagerModel.value} />
        </>
      )
      const upgradeAllIcon = proxiesTabShow.value === PROXY_TAB_TYPE.PROVIDER &&
        can('proxyProviderUpdate') && (
          <button
            class="btn btn-circle btn-sm"
            disabled={isBackendSwitching.value || isUpgrading.value}
            onClick={handlerClickUpdateAllProviders}
          >
            <ArrowPathIcon class={['h-4 w-4', isUpgrading.value && 'animate-spin']} />
          </button>
        )
      const modeSelect = can('modeSwitch') && modeList.value.length > 1 && (
        <SelectInput
          class={['select select-sm', isLargeCtrlsBar.value ? 'min-w-40' : 'min-w-24']}
          disabled={isBackendSwitching.value}
          modelValue={configs.value.mode}
          onUpdate:modelValue={(value) => handlerModeChange(value as string)}
          options={modeList.value.map((value) => ({
            value,
            label: needTranslateModes.value ? t(value.toLowerCase()) : value,
          }))}
        />
      )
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
            hasProviders.value ? 'ml-auto max-w-36' : 'max-w-[60%]',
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
          class={[
            'btn btn-circle btn-sm',
            twoColumnProxyGroup.value &&
              proxiesTabShow.value === PROXY_TAB_TYPE.PROXIES &&
              'max-sm:hidden',
          ]}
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
                {hasSmartGroup.value && (
                  <div class="setting-item">
                    <div class="setting-item-label">{t('useSmartGroupSort')}</div>
                    <input
                      class="toggle"
                      type="checkbox"
                      v-model={useSmartGroupSort.value}
                    />
                  </div>
                )}
                <div class="setting-item">
                  <div class="setting-item-label">{t('groupProxiesByProvider')}</div>
                  <input
                    type="checkbox"
                    class="toggle"
                    v-model={groupProxiesByProvider.value}
                  />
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
          {(hasProviders.value || mobileBackendSwitch) && (
            <div class="flex items-center gap-2">
              {hasProviders.value && tabs}
              {upgradeAllIcon}
              {mobileBackendSwitch}
              {!hasProviders.value && mobileBackendSwitch && (
                <BackendVersion class="ml-auto min-w-0 text-xs" />
              )}
            </div>
          )}
          <div class="flex w-full gap-2">
            {modeSelect}
            {searchInput}
            {settingsModal}
            {manageEntriesIcon}
            {toggleCollapseAll}
            {latencyTestAll}
          </div>
        </div>
      ) : (
        <div class="flex gap-2 p-2">
          {hasProviders.value && tabs}
          {modeSelect}
          <div class="flex flex-1">{searchInput}</div>
          {upgradeAllIcon}
          {settingsModal}
          {manageEntriesIcon}
          {toggleCollapseAll}
          {latencyTestAll}
        </div>
      )

      return <CtrlsBar solid={foldersUiVisible.value}>{content}</CtrlsBar>
    }
  },
})
