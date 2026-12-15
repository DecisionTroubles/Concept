import type { Node, NodeDocumentInput, WorkspaceState } from '@/bindings'
import { note } from '../unit/fixtures'
export const fixture = note('systems')
fixture.title = 'Systems thinking'
fixture.pages = [
  {
    kind: 'content',
    id: 'overview',
    title: 'See the whole',
    layout: 'article',
    blocks: [
      {
        kind: 'markdown',
        id: 'intro',
        text: '# A world of connections\n\nA system is more than a collection of parts. Its behavior emerges from the way those parts interact.\n\nExplore feedback, emergence, and the structures beneath them.',
      },
      {
        kind: 'callout',
        id: 'tip',
        tone: 'tip',
        text: 'Follow one idea at a time. Every topic can open into a deeper system.',
      },
    ],
  },
  {
    kind: 'content',
    id: 'questions',
    title: 'Questions to carry',
    layout: 'article',
    blocks: [
      {
        kind: 'markdown',
        id: 'questions-text',
        text: '## Look for the pattern\n\n- What changes over time?\n- What feeds back into the system?\n- Which connections matter most?',
      },
    ],
  },
]
let revision = 'initial'
let saved: Node = { ...fixture }
const legacyScene = new URLSearchParams(location.search).has('legacy')
const sceneMode = location.pathname.startsWith('/scene')
const scoped = (id: string) => `15:starter-example:4:note:${id}`
export const sceneNodes: Node[] = [
  ['welcome', 'Explore ideas', []],
  ['author', 'Author your notes', []],
  ['explore', 'Follow connections', []],
  ['topics', 'Build a topic', ['welcome']],
  ['relations', 'Connect ideas', ['welcome', 'explore']],
  ['pages', 'Compose pages', ['author']],
  ['source', 'Edit source files', ['author']],
  ['nested', 'Explore deeper', ['topics']],
].map(([id, title, parents]) => ({
  ...note(scoped(String(id))),
  pack_id: 'starter-example',
  title: String(title),
  parent_node_id: null,
  parent_node_ids: (parents as string[]).map(scoped),
  layer_id: 'main',
  layer_ids: ['main'],
  note_type_id: 'concept',
  pos_x: null,
  pos_y: null,
  pos_z: null,
  pages: structuredClone(fixture.pages),
}))
if (legacyScene) {
  sceneNodes.splice(
    0,
    sceneNodes.length,
    ...['welcome', 'explore', 'author'].map((id, index) => ({
      ...note(scoped(id)),
      pack_id: 'starter-example',
      title: ['Your knowledge space', 'Explore a system', 'Author your notes'][index]!,
      parent_node_id: null,
      parent_node_ids: index ? [scoped('welcome')] : [],
      layer_id: 'main',
      layer_ids: ['main'],
      note_type_id: 'concept',
      pos_x: null,
      pos_y: null,
      pos_z: null,
      pages: structuredClone(fixture.pages),
    }))
  )
}
if (!legacyScene)
  for (const [id, source, target, layer] of [
    ['topic-link', 'topics', 'relations', 'links'],
    ['page-link', 'pages', 'source', 'links'],
    ['path', 'welcome', 'author', 'paths'],
  ]) {
    for (const node of sceneNodes.filter(node => node.id === scoped(source!) || node.id === scoped(target!)))
      node.connections.push({
        id: id!,
        source_id: scoped(source!),
        canonical_target_id: scoped(target!),
        outgoing: node.id === scoped(source!),
        directed: false,
        metadata: '{}',
        rationale: 'Related across topics and levels.',
        style: null,
        target_id: node.id === scoped(source!) ? scoped(target!) : scoped(source!),
        edge_type: 'Semantic',
        relation_id: null,
        connection_layer_ids: [layer!],
        weight: 1,
      })
  }
const world = {
  id: sceneMode ? 'starter-example' : 'pack',
  name: 'Start exploring',
  config_json: JSON.stringify({ layout: { mode: 'solar' } }),
  created_at: '0',
}
const noteType = {
  id: 'concept',
  name: 'Note',
  world_id: world.id,
  base_note_type_id: null,
  fields: ['Summary'],
  schema_json: '{}',
  layout_json: '{}',
  metadata: '{}',
  is_default: true,
  created_at: '0',
  updated_at: '0',
}
if (sceneMode) saved = sceneNodes[0]!
let recovery: string | null = null
const state = (): WorkspaceState => ({
  pack_id: world.id,
  revision_id: revision,
  pending_files: 0,
  conflicts: [],
  source_update: null,
  source_error: null,
})
const rpc = {
  get_workspace_state: async () => state(),
  refresh_workspace_sources: async () => state(),
  get_source_conflicts: async () => [],
  get_world_config: async () => world,
  get_world_packs: async () => [
    {
      world_id: world.id,
      world_name: world.name,
      pack_path: 'fixture/pack.json',
      source_kind: 'local',
      valid: true,
      is_active: true,
      is_loaded: true,
      error: null,
    },
  ],
  get_pack_registry: async () => [],
  get_layers: async () => [
    { id: 'main', name: 'Main', display_order: 0, filter_json: '{}', metadata: '{}', created_at: '0' },
  ],
  get_connection_layers: async () => [
    {
      id: 'links',
      name: 'Connections',
      description: 'Concept connections across levels.',
      display_order: 0,
      layout_mode: 'cluster' as const,
      style: {
        color: '#5DE8F5',
        shape: 'arc' as const,
        width: 2.2,
        arcHeight: 1.05,
        dashSize: 0,
        gapSize: 0.18,
        opacity: 0.98,
      },
      metadata: JSON.stringify({ style: { shape: 'arc', color: '#5DE8F5', arc_height: 1.05 } }),
      created_at: '0',
    },
    {
      id: 'paths',
      name: 'Learning paths',
      description: 'Progression across concepts.',
      display_order: 1,
      layout_mode: 'flow' as const,
      style: {
        color: '#E879F9',
        shape: 'arc' as const,
        width: 2.2,
        arcHeight: 1.9,
        dashSize: 0.52,
        gapSize: 0.18,
        opacity: 0.98,
      },
      metadata: JSON.stringify({
        style: { shape: 'arc', color: '#E879F9', arc_height: 1.9, dash_size: 0.52, gap_size: 0.18 },
      }),
      created_at: '0',
    },
  ],
  get_relation_kinds: async () => [],
  get_note_types: async () => [noteType],
  get_node_progress: async () => [],
  get_scheduler_algorithms: async () => [],
  get_review_events: async () => [],
  get_content_history: async () => [],
  get_recovery_draft: async () => recovery,
  save_recovery_draft: async (_nodeId: string, document: string) => {
    recovery = document
    return null
  },
  save_node_document: async (input: NodeDocumentInput) => {
    if (input.expected_revision !== revision)
      throw { code: 'conflict', current_revision: revision, conflict_id: input.node_id }
    revision = crypto.randomUUID()
    saved = {
      ...saved,
      title: input.title,
      note_fields: input.fields,
      pages: input.pages,
      tags: input.tags,
      note_type_id: input.note_type_id,
      content_data: input.content,
    }
    recovery = null
    if (sceneMode) {
      const index = sceneNodes.findIndex(node => node.id === input.node_id)
      if (index >= 0) sceneNodes[index] = saved
    }
    return { node: saved, workspace: state() }
  },
  get_nodes: async () => (sceneMode ? sceneNodes : [saved]),
  set_subset: async () => null,
  connect_notes: async () => ({
    id: 'mock-edge',
    source_id: saved.id,
    target_id: saved.id,
    edge_type: 'Explains',
    relation_id: null,
    weight: 1,
    created_at: '0',
  }),
  upsert_perspective: async (input: { name: string; description: string; display_order: number }) => ({
    id: crypto.randomUUID(),
    name: input.name,
    description: input.description,
    display_order: input.display_order,
    layout_mode: 'cluster' as const,
    style: {
      color: '#5DE8F5',
      shape: 'arc' as const,
      width: 2.2,
      arcHeight: 1.05,
      dashSize: 0,
      gapSize: 0.18,
      opacity: 0.98,
    },
    metadata: '{}',
    created_at: '0',
  }),
}
export function useTauRPC() {
  return rpc
}
