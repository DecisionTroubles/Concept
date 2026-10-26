export interface ThemePreset {
  id: string
  name: string
  description: string
  vars: Record<string, string>
}

export const DEFAULT_THEMES: ThemePreset[] = [
  {
    id: 'neon-night',
    name: 'Neon Night',
    description: 'Quiet dark surfaces with cyan, magenta and warm topic lights',
    vars: {
      '--app-canvas-bg': '#070A12',
      '--app-overlay-bg': '#101622',
      '--app-overlay-border': '#29364A',
      '--app-surface-raised': '#182233',
      '--app-text-primary': '#E7EDF5',
      '--app-text-secondary': '#A5B2C6',
      '--app-accent': '#5DE8F5',
      '--app-accent-secondary': '#E879F9',
      '--app-warning': '#F5D76E',
      '--app-danger': '#FF7B86',
      '--app-node-grammar': '#5DE8F5',
      '--app-node-kanji': '#F5D76E',
      '--app-node-vocab': '#79DCC5',
      '--app-node-particle': '#E879F9',
      '--app-node-concept': '#A996FF',
      '--app-node-root': '#F5D76E',
    },
  },
  {
    id: 'midnight-blue',
    name: 'Midnight Blue',
    description: 'Dark, cool, high-contrast default',
    vars: {
      '--app-canvas-bg': '#080b14',
      '--app-overlay-bg': 'rgba(10, 13, 24, 0.96)',
      '--app-overlay-border': 'rgba(255, 255, 255, 0.1)',
      '--app-text-primary': '#e8eaf0',
      '--app-text-secondary': '#7a8099',
      '--app-accent': '#5b8fff',
      '--app-node-grammar': '#6aa8ff',
      '--app-node-kanji': '#ffb347',
      '--app-node-vocab': '#39e58f',
      '--app-node-particle': '#ff7096',
      '--app-node-concept': '#9f83ff',
      '--app-node-root': '#8fd8ff',
    },
  },
  {
    id: 'graphite-amber',
    name: 'Graphite Amber',
    description: 'Muted graphite with warm accents',
    vars: {
      '--app-canvas-bg': '#0e1014',
      '--app-overlay-bg': 'rgba(18, 19, 22, 0.96)',
      '--app-overlay-border': 'rgba(255, 210, 120, 0.18)',
      '--app-text-primary': '#f1ede3',
      '--app-text-secondary': '#a79b86',
      '--app-accent': '#f2a341',
      '--app-node-grammar': '#6db6ff',
      '--app-node-kanji': '#ffca72',
      '--app-node-vocab': '#66e5a8',
      '--app-node-particle': '#ff8a7d',
      '--app-node-concept': '#b296ff',
      '--app-node-root': '#7ee5d4',
    },
  },
  {
    id: 'deep-forest',
    name: 'Deep Forest',
    description: 'Low-glare green-tinted night theme',
    vars: {
      '--app-canvas-bg': '#09110d',
      '--app-overlay-bg': 'rgba(10, 20, 14, 0.95)',
      '--app-overlay-border': 'rgba(95, 215, 165, 0.2)',
      '--app-text-primary': '#dff6eb',
      '--app-text-secondary': '#87a99c',
      '--app-accent': '#52c18f',
      '--app-node-grammar': '#7fb8ff',
      '--app-node-kanji': '#ffc46f',
      '--app-node-vocab': '#5ee0a2',
      '--app-node-particle': '#ff86a8',
      '--app-node-concept': '#a48fff',
      '--app-node-root': '#80e9dd',
    },
  },
]
