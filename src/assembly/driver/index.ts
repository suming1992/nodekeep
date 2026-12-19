import { singboxDriver } from './singbox'
import type { Driver } from './types'

export const driver = (): Driver => singboxDriver

export * from './types'
