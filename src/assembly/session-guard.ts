import { activeBackend } from '@/store/setup'

let generation = 0

export const invalidateSession = () => {
  generation++
}

// A retry or an A → B → A switch can reuse the same backend UUID.
export const captureSession = () => {
  const backend = activeBackend.value
  const current = generation
  return () => generation === current && activeBackend.value === backend
}
