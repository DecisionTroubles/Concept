import type { Component } from 'vue'
import type { NodeWorkspaceExtension } from '@/core/nodeExtensions'
import type { AppPlugin } from '@/core/plugin'
import type { ModuleSlot } from '@/core/modules'
import { DEFAULT_THEMES, type ThemePreset } from '@/core/themes'

export class AppKernel {
  private modules = new Map<ModuleSlot, Component>()
  private nodeWorkspaceExtensions: NodeWorkspaceExtension[] = []
  private themes = new Map<string, ThemePreset>()
  private plugins = new Map<string, AppPlugin>()

  constructor() {
    for (const theme of DEFAULT_THEMES) this.themes.set(theme.id, theme)
  }

  async install(plugin: AppPlugin): Promise<void> {
    if (this.plugins.has(plugin.id)) return
    if (plugin.apiVersion !== undefined && plugin.apiVersion !== 1)
      throw new Error(`Unsupported plugin API: ${plugin.id}`)
    for (const dependency of plugin.requires ?? []) {
      if (!this.plugins.has(dependency)) throw new Error(`Plugin ${plugin.id} requires ${dependency}`)
    }
    const ids = new Set(this.nodeWorkspaceExtensions.map(extension => extension.id))
    for (const extension of plugin.nodeWorkspaceExtensions ?? []) {
      if (ids.has(extension.id)) throw new Error(`Duplicate extension: ${extension.id}`)
      ids.add(extension.id)
    }
    try {
      await plugin.setup?.()
    } catch (error) {
      await plugin.dispose?.()
      throw error
    }

    if (plugin.modules) {
      for (const [slot, module] of Object.entries(plugin.modules)) {
        if (!module) continue
        this.modules.set(slot as ModuleSlot, module)
      }
    }

    if (plugin.nodeWorkspaceExtensions) {
      this.nodeWorkspaceExtensions.push(...plugin.nodeWorkspaceExtensions)
      this.nodeWorkspaceExtensions.sort((a, b) => (a.order ?? 0) - (b.order ?? 0))
    }

    if (plugin.themes) {
      for (const theme of plugin.themes) this.themes.set(theme.id, theme)
    }

    this.plugins.set(plugin.id, plugin)
  }

  async dispose(): Promise<void> {
    for (const plugin of [...this.plugins.values()].reverse()) {
      try {
        await plugin.dispose?.()
      } catch (error) {
        console.error(`Plugin disposal failed: ${plugin.id}`, error)
      }
    }
    this.modules.clear()
    this.nodeWorkspaceExtensions = []
    this.plugins.clear()
  }

  getModule(slot: ModuleSlot): Component {
    const component = this.modules.get(slot)
    if (!component) {
      throw new Error(`[kernel] Missing module for slot: ${slot}`)
    }
    return component
  }

  listThemes(): ThemePreset[] {
    return Array.from(this.themes.values())
  }

  hasTheme(id: string): boolean {
    return this.themes.has(id)
  }

  listNodeWorkspaceExtensions(): NodeWorkspaceExtension[] {
    return [...this.nodeWorkspaceExtensions]
  }
}

export const appKernel = new AppKernel()
