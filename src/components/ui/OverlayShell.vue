<script setup lang="ts">
import { DialogRoot, DialogPortal, DialogOverlay, DialogContent, DialogTitle, DialogDescription } from 'reka-ui'
withDefaults(
  defineProps<{ open: boolean; title?: string; subtitle?: string; widthClass?: string; heightClass?: string }>(),
  { title: 'Workspace' }
)
const emit = defineEmits<{ close: [] }>()
</script>
<template>
  <DialogRoot
    :open="open"
    @update:open="
      value => {
        if (!value) emit('close')
      }
    "
  >
    <DialogPortal>
      <DialogOverlay class="overlay-backdrop" />
      <DialogContent class="overlay-shell" :class="[widthClass, heightClass]">
        <div class="overlay-head">
          <div class="overlay-title-wrap">
            <DialogTitle class="overlay-title"
              ><slot name="title">{{ title }}</slot></DialogTitle
            >
            <DialogDescription v-if="subtitle" class="overlay-subtitle">{{ subtitle }}</DialogDescription>
            <DialogDescription v-else class="sr-only">{{ title }}</DialogDescription>
          </div>
          <div class="overlay-actions">
            <slot name="actions" /><button class="overlay-close" @click="emit('close')" aria-label="Close window">
              Esc
            </button>
          </div>
        </div>
        <div class="overlay-body"><slot /></div>
      </DialogContent>
    </DialogPortal>
  </DialogRoot>
</template>
<style scoped>
.overlay-backdrop {
  position: fixed;
  inset: 0;
  z-index: var(--z-buffer-modal);
  background: rgba(0, 0, 0, 0.42);
  backdrop-filter: blur(6px);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 20px;
}

.overlay-shell {
  position: fixed;
  top: 50%;
  left: 50%;
  transform: translate(-50%, -50%);
  z-index: var(--z-buffer-modal);
  outline: none;
  max-width: calc(100vw - 32px);
  max-height: calc(100dvh - 32px);
  width: min(1100px, 100%);
  height: min(86vh, 860px);
  display: flex;
  flex-direction: column;
  overflow: hidden;
  border-radius: 14px;
  border: 1px solid var(--app-overlay-border);
  background: var(--app-overlay-bg);
  box-shadow: 0 16px 40px rgba(0, 0, 0, 0.55);
}

.overlay-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 10px 12px;
  border-bottom: 1px solid rgba(255, 255, 255, 0.08);
}

.overlay-title-wrap {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.overlay-title {
  font-size: 13px;
  font-weight: 700;
  letter-spacing: 0.04em;
  color: var(--app-text-primary);
}

.overlay-subtitle {
  font-size: 11px;
  color: var(--app-text-secondary);
}

.overlay-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}

.overlay-close {
  border: none;
  border-radius: 8px;
  background: rgba(255, 255, 255, 0.05);
  color: #94a0c0;
  cursor: pointer;
  font-size: 11px;
  padding: 6px 10px;
}

.overlay-body {
  flex: 1;
  min-height: 0;
  overflow: auto;
}

.overlay-shell-enter-active,
.overlay-shell-leave-active {
  transition: opacity 0.16s ease;
}

.overlay-shell-enter-from,
.overlay-shell-leave-to {
  opacity: 0;
}
</style>
