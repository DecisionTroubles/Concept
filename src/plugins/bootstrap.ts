import { appKernel } from '@/core/kernel'
import { corePlugins } from '@/plugins/corePlugins'
import { loadUserPlugins } from '@/plugins/userPlugins'

let bootstrapped = false

export async function bootstrapPlugins() {
  if (bootstrapped) return

  for (const plugin of corePlugins) {
    await appKernel.install(plugin)
  }

  for (const plugin of await loadUserPlugins()) {
    try {
      await appKernel.install(plugin)
    } catch (error) {
      console.error(`Plugin ${plugin.id} was disabled`, error)
    }
  }
  bootstrapped = true
}
