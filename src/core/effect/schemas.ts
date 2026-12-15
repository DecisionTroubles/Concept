import { Option, Schema } from 'effect'

const FocusViewConfigSchema = Schema.Struct({
  rings: Schema.optional(Schema.Number),
  ring_radius: Schema.optional(Schema.Number),
})

export const WorldConfigPayloadSchema = Schema.Struct({
  layout: Schema.optional(
    Schema.Struct({
      mode: Schema.optional(Schema.Literals(['solar', 'force'])),
    })
  ),
  metadata: Schema.optional(
    Schema.Struct({
      description: Schema.optional(Schema.String),
      root_notes: Schema.optional(Schema.Array(Schema.String)),
      inter_group_spacing: Schema.optional(Schema.Number),
      focus_view: Schema.optional(FocusViewConfigSchema),
    })
  ),
})

export type WorldConfigPayload = typeof WorldConfigPayloadSchema.Type

const WorldConfigJsonSchema = Schema.fromJsonString(WorldConfigPayloadSchema)

export function decodeWorldConfig(raw: string | null | undefined): WorldConfigPayload {
  if (!raw) return {}
  return Option.getOrElse(Schema.decodeUnknownOption(WorldConfigJsonSchema)(raw), () => ({}))
}

const LayerMetadataJsonSchema = Schema.fromJsonString(
  Schema.Struct({
    index: Schema.optional(Schema.Number),
  })
)

export function decodeLayerIndex(raw: string | null | undefined): number | null {
  if (!raw) return null
  return Option.getOrUndefined(Schema.decodeUnknownOption(LayerMetadataJsonSchema)(raw))?.index ?? null
}

export const RecoveryDraftSchema = Schema.Struct({
  request_id: Schema.String,
  expected_revision: Schema.String,
  node_id: Schema.String,
  title: Schema.String,
  note_type_id: Schema.NullOr(Schema.String),
  fields: Schema.Record(Schema.String, Schema.String),
  content: Schema.NullOr(Schema.String),
  tags: Schema.Array(Schema.String),
  pages: Schema.Array(Schema.Unknown),
})

export type RecoveryDraft = typeof RecoveryDraftSchema.Type

const RecoveryDraftJsonSchema = Schema.fromJsonString(RecoveryDraftSchema)

export function decodeRecoveryDraft(raw: string, expectedNodeId: string): RecoveryDraft | null {
  const parsed = Option.getOrUndefined(Schema.decodeUnknownOption(RecoveryDraftJsonSchema)(raw))
  if (!parsed || parsed.node_id !== expectedNodeId) return null
  return parsed
}

export function extractGroupTags(tags: readonly string[]): string[] {
  const groups = new Set<string>()
  for (const tag of tags) {
    const lower = tag.toLowerCase()
    if (lower.startsWith('group:')) groups.add(tag.slice(6))
    else if (lower.startsWith('cluster:')) groups.add(tag.slice(8))
  }
  return Array.from(groups)
}
