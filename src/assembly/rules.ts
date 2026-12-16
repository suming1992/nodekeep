import type { Rule, RuleProvider } from '@/types'
import { ref } from 'vue'
import { can, clashRulesAvailable, core, Core } from './backend'
import { driver } from './driver'
import { captureSession } from './session-guard'

export const rules = ref<Rule[]>([])
export const ruleProviderList = ref<RuleProvider[]>([])

export const fetchRules = async () => {
  const optional = core.value === Core.Singbox && driver().type === 'clash'
  if (!can('rulesPage') && (!optional || clashRulesAvailable.value === false)) return
  const current = captureSession()
  const payload = await driver().rules.fetch(optional)
  if (!current()) return

  if (optional) clashRulesAvailable.value = payload.available !== false
  rules.value = payload.rules
  ruleProviderList.value = payload.providers
}

export const toggleRuleDisabled = (rule: Rule, disabled: boolean) =>
  can('ruleToggle')
    ? driver().rules.toggleDisabled(rule, disabled)
    : Promise.reject(new Error('Rule editing unavailable'))

export const updateRuleProvider = (name: string) =>
  can('ruleProviders')
    ? driver().rules.updateProvider(name)
    : Promise.reject(new Error('Rule providers unavailable'))
