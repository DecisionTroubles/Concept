import type { ConnectionLayer } from '@/bindings'
export interface RelationStyle {
  color: string
  width: number
  shape: 'straight' | 'arc' | 'wave'
  arcHeight: number
  dashSize: number
  gapSize: number
  opacity: number
}
function object(raw: unknown): Record<string, unknown> {
  if (typeof raw === 'string') {
    try {
      return object(JSON.parse(raw))
    } catch {
      return {}
    }
  }
  return raw && typeof raw === 'object' && !Array.isArray(raw) ? (raw as Record<string, unknown>) : {}
}
const finite = (value: unknown, fallback: number) =>
  typeof value === 'number' && Number.isFinite(value) ? value : fallback
export function relationStyle(
  layer?: Pick<ConnectionLayer, 'id' | 'metadata'>,
  edgeType = '',
  metadata?: string
): RelationStyle {
  const md = object(layer?.metadata)
  const identity = String(md.source_id ?? layer?.id?.split(':').at(-1) ?? '')
  const legacy = { composition: 0, usage: 1.05, register: 1.9, memory: 2.8 }[identity]
  const edge = object(metadata)
  const style = { ...object(md.edge_style), ...object(md.style), ...object(edge.edge_style), ...object(edge.style) }
  const arcHeight = Math.max(-20, Math.min(20, finite(style.arc_height, legacy ?? (edgeType === 'Semantic' ? 0.9 : 0))))
  return {
    color:
      typeof style.color === 'string' && /^#[\da-f]{3,8}$/i.test(style.color)
        ? style.color
        : edgeType === 'Prerequisite'
          ? '#60a5fa'
          : edgeType === 'UserDefined'
            ? '#f59e0b'
            : '#94a3b8',
    width: Math.max(0.5, Math.min(10, finite(style.width, edgeType === 'Prerequisite' ? 3.2 : 2.2))),
    shape:
      style.shape === 'straight' || style.shape === 'wave' || style.shape === 'arc'
        ? style.shape
        : arcHeight
          ? 'arc'
          : 'straight',
    arcHeight,
    dashSize: Math.max(0, finite(style.dash_size, identity === 'register' ? 0.52 : identity === 'memory' ? 0.14 : 0)),
    gapSize: Math.max(0.01, finite(style.gap_size, identity === 'memory' ? 0.38 : 0.18)),
    opacity: Math.max(0.1, Math.min(1, finite(style.opacity, 0.98))),
  }
}
