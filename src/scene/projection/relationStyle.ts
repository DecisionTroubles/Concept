import { Option, Schema } from 'effect'
import type { ConnectionLayer, PerspectiveStyle } from '@/bindings'

export interface RelationStyle {
  color: string
  width: number
  shape: 'straight' | 'arc' | 'wave'
  arcHeight: number
  dashSize: number
  gapSize: number
  opacity: number
}

const PartialStyleSchema = Schema.Struct({
  color: Schema.optional(Schema.String),
  width: Schema.optional(Schema.Number),
  shape: Schema.optional(Schema.Literals(['straight', 'arc', 'wave'])),
  arc_height: Schema.optional(Schema.Number),
  arcHeight: Schema.optional(Schema.Number),
  dash_size: Schema.optional(Schema.Number),
  dashSize: Schema.optional(Schema.Number),
  gap_size: Schema.optional(Schema.Number),
  gapSize: Schema.optional(Schema.Number),
  opacity: Schema.optional(Schema.Number),
})

const MetadataStyleJsonSchema = Schema.fromJsonString(
  Schema.Struct({
    source_id: Schema.optional(Schema.String),
    edge_style: Schema.optional(PartialStyleSchema),
    style: Schema.optional(PartialStyleSchema),
  })
)

const clamp = (value: number, min: number, max: number) => Math.max(min, Math.min(max, value))

export function relationStyle(
  layer?: Pick<ConnectionLayer, 'id' | 'metadata'> & { style?: PerspectiveStyle },
  edgeType = '',
  metadata?: string,
  edgeStyle?: PerspectiveStyle | null
): RelationStyle {
  if (edgeStyle) {
    return {
      color: edgeStyle.color,
      width: clamp(edgeStyle.width, 0.5, 10),
      shape: edgeStyle.shape,
      arcHeight: clamp(edgeStyle.arcHeight, -20, 20),
      dashSize: Math.max(0, edgeStyle.dashSize),
      gapSize: Math.max(0.01, edgeStyle.gapSize),
      opacity: clamp(edgeStyle.opacity, 0.1, 1),
    }
  }
  if (layer?.style && (!metadata || metadata === '{}')) {
    return {
      color: layer.style.color,
      width: clamp(layer.style.width, 0.5, 10),
      shape: layer.style.shape,
      arcHeight: clamp(layer.style.arcHeight, -20, 20),
      dashSize: Math.max(0, layer.style.dashSize),
      gapSize: Math.max(0.01, layer.style.gapSize),
      opacity: clamp(layer.style.opacity, 0.1, 1),
    }
  }

  // Fallback for lightweight unit-test fixtures that only pass raw metadata strings.
  const layerParsed = layer?.metadata
    ? (Option.getOrUndefined(Schema.decodeUnknownOption(MetadataStyleJsonSchema)(layer.metadata)) ?? {})
    : {}
  const edgeParsed = metadata
    ? (Option.getOrUndefined(Schema.decodeUnknownOption(MetadataStyleJsonSchema)(metadata)) ?? {})
    : {}
  const identity = layerParsed.source_id ?? layer?.id?.split(':').at(-1) ?? ''
  const legacyArc = ({ composition: 0, usage: 1.05, register: 1.9, memory: 2.8 } as Record<string, number>)[identity]
  const style = {
    ...layerParsed.edge_style,
    ...layerParsed.style,
    ...edgeParsed.edge_style,
    ...edgeParsed.style,
  }
  const rawArc = style.arc_height ?? style.arcHeight ?? legacyArc ?? (edgeType === 'Semantic' ? 0.9 : 0)
  const arcHeight = clamp(Number.isFinite(rawArc) ? rawArc : 0, -20, 20)
  const color =
    style.color && /^#[\da-f]{3,8}$/i.test(style.color)
      ? style.color
      : edgeType === 'Prerequisite'
        ? '#60a5fa'
        : edgeType === 'UserDefined'
          ? '#f59e0b'
          : '#94a3b8'

  return {
    color,
    width: clamp(style.width ?? (edgeType === 'Prerequisite' ? 3.2 : 2.2), 0.5, 10),
    shape: style.shape ?? (arcHeight ? 'arc' : 'straight'),
    arcHeight,
    dashSize: Math.max(0, style.dash_size ?? style.dashSize ?? (identity === 'register' ? 0.52 : identity === 'memory' ? 0.14 : 0)),
    gapSize: Math.max(0.01, style.gap_size ?? style.gapSize ?? (identity === 'memory' ? 0.38 : 0.18)),
    opacity: clamp(style.opacity ?? 0.98, 0.1, 1),
  }
}
