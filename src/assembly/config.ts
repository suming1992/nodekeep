import type { DNSQuery } from '@/types'
import { driver } from './driver'

export const queryDNS = (params: { name: string; type: string }): Promise<DNSQuery> =>
  driver().config.queryDNS(params)
