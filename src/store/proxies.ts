import { useStorage } from '@/composables/use-storage'
import { ref } from 'vue'

export const proxiesFilter = ref('')
export const hiddenGroupMap = useStorage<Record<string, boolean>>('config/hidden-group-map', {})
