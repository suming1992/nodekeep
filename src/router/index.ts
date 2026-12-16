import { can } from '@/assembly/backend'
import { BRAND } from '@/config/brand'
import { ROUTE_NAME } from '@/constant'
import { resolvePageTransition } from '@/helper/page-transition'
import { getLabelFromBackend } from '@/helper/utils'
import { i18n } from '@/i18n'
import { language } from '@/store/settings'
import { activeBackend } from '@/store/setup'
import ConnectionsPage from '@/views/ConnectionsPage.vue'
import HomePage from '@/views/HomePage.vue'
import LogsPage from '@/views/LogsPage.vue'
import OverviewPage from '@/views/OverviewPage.vue'
import ProxiesPage from '@/views/ProxiesPage.vue'
import RulesPage from '@/views/RulesPage.vue'
import SettingsPage from '@/views/SettingsPage.vue'
import SetupPage from '@/views/SetupPage.vue'
import { useTitle } from '@vueuse/core'
import { watch } from 'vue'
import { createRouter, createWebHashHistory } from 'vue-router'

const childrenRouter = [
  {
    path: 'proxies',
    name: ROUTE_NAME.proxies,
    component: ProxiesPage,
  },
  {
    path: 'overview',
    name: ROUTE_NAME.overview,
    component: OverviewPage,
  },
  {
    path: 'connections',
    name: ROUTE_NAME.connections,
    component: ConnectionsPage,
  },
  {
    path: 'logs',
    name: ROUTE_NAME.logs,
    component: LogsPage,
  },
  {
    path: 'rules',
    name: ROUTE_NAME.rules,
    component: RulesPage,
  },
  {
    path: 'settings',
    name: ROUTE_NAME.settings,
    component: SettingsPage,
  },
]

const router = createRouter({
  history: createWebHashHistory(import.meta.env.BASE_URL),
  routes: [
    {
      path: '/',
      redirect: ROUTE_NAME.proxies,
      component: HomePage,
      children: childrenRouter,
    },
    {
      path: '/setup',
      name: ROUTE_NAME.setup,
      component: SetupPage,
    },
    {
      path: '/:catchAll(.*)',
      redirect: ROUTE_NAME.proxies,
    },
  ],
})

const title = useTitle(BRAND.name)
const setTitleByName = (name: string | symbol | undefined) => {
  if (typeof name === 'string' && activeBackend.value) {
    title.value = `${getLabelFromBackend(activeBackend.value)} | ${i18n.global.t(name)}`
  } else {
    title.value = BRAND.name
  }
}

const isRouteAvailable = (name: string | symbol | undefined) => {
  switch (name) {
    case ROUTE_NAME.rules:
      return can('rulesPage')
    case ROUTE_NAME.connections:
      return can('connectionStream')
    case ROUTE_NAME.logs:
      return can('logStream')
    case ROUTE_NAME.overview:
      return can('trafficStream')
    default:
      return true
  }
}

router.beforeEach((to, from) => {
  resolvePageTransition(to, from)

  if (!activeBackend.value && to.name !== ROUTE_NAME.setup) {
    return { name: ROUTE_NAME.setup, query: to.query }
  }

  if (activeBackend.value && !isRouteAvailable(to.name)) {
    return { name: ROUTE_NAME.proxies, replace: true }
  }
})

watch(
  [
    () => activeBackend.value?.uuid,
    () => router.currentRoute.value.name,
    () => isRouteAvailable(router.currentRoute.value.name),
  ],
  ([uuid, routeName, available]) => {
    if (uuid && routeName && !available) {
      router.replace({ name: ROUTE_NAME.proxies })
    }
  },
  { immediate: true },
)

router.afterEach((to) => {
  setTitleByName(to.name)
})

watch([language, activeBackend], () => {
  setTimeout(() => {
    setTitleByName(router.currentRoute.value.name)
  })
})

export default router
