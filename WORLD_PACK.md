# Editable packs

A pack owns an independent knowledge workspace. Its world is its spatial presentation. Notes, subsets, visibility layers, semantic relations, templates and assets resolve within that pack. Exported runtime JSON is a derived artifact, not a second authoring authority.

## Formats

The reader accepts source-v1 and runtime 2 for compatibility. New scaffolds and exports use source-v2 and runtime 3. Legacy parent shorthand is converted to anchored subsets before acceptance. Duplicate labels are permitted; duplicate IDs are rejected.

```text
pack.toml
notes/<filename>.md
note-types/<filename>.toml
subsets/<filename>.toml
layers/<filename>.toml
relation-kinds/<filename>.toml
relation-layers/<filename>.toml
relations/<filename>.toml
relation-groups/<filename>.toml
assets/<content-hash>.<extension>
```

Optional theme.toml remains supported. Legacy nodes/, connection-layers/ and groups/ are readable. Embedded IDs identify documents, so renaming a file does not rename its note. Export hashes IDs unsuitable for filenames rather than interpreting them as paths.

## Manifest

```toml
version = "source-v2"

[world]
id = "systems"
name = "Systems"
root_notes = ["feedback"]
default_note_type = "concept"

[authoring]
default_layer = "main"

[layout]
mode = "solar"
```

The stable world ID is also the pack identity. A display-name change does not change ownership. The renderer currently discovers overview roots through containment; honoring every authored root/view configuration remains an implementation gate.

## Note

```markdown
+++
id = "feedback"
title = "Feedback"
node_type = "concept"
note_type = "concept"
layers = ["main"]
tags = ["systems"]

[fields]
Summary = "Outputs can affect future inputs."

[[pages]]
kind = "content"
id = "overview"
title = "The idea"
layout = "article"

[[pages.blocks]]
kind = "markdown"
id = "explanation"
text = "# Feedback\n\nFollow the loop, then ask what it amplifies."
+++
Long Markdown belongs here. Fenced code and Unicode headings are retained.
```

In source-v2, explicit field keys are authoritative; English headings do not infer field identity. Legacy source-v1 retains its compatibility mapping. A plain note may omit note_type. Every note still has a readable fallback.

Pages are ordered, with article, split, gallery or sequence layouts. Blocks use generated Rust/TypeScript discriminated unions: markdown, field, code, image, audio, video, callout, relations and noteLink. IDs are stable and unique within a note. Links and media must resolve in the owning pack. Extension pages provide extension_id and fallback_markdown.

## Organization and links

```toml
# subsets/feedback.toml
id = "feedback-system"
anchor_note_id = "feedback"
members = ["reinforcement", "balance"]
```

A note may be in several subsets, but an anchor owns at most one subset and containment cannot cycle. Removing membership does not remove the note. Layers are independently selectable visibility groups. Relation layers control visible links.

```toml
# layers/main.toml
id = "main"
label = "Main"
display_order = 0

# relation-layers/connections.toml uses the same basic shape.
```

```toml
# relation-kinds/explains.toml
id = "explains"
label = "Explains"
directed = true
default_weight = 1.0
```

```toml
# relations/loop-example.toml
id = "loop-example"
source_id = "feedback"
target_id = "balance"
relation_id = "explains"
edge_type = "Explains"
connection_layer_membership = ["connections"]

[metadata]
example = true
```

Relation groups contain id, name and an ordered relations array. Full relation schemas, inverse labels, endpoint constraints and their editor are still being completed; arbitrary preserved metadata is not a substitute for enforced rules.

## Preservation and synchronization

Exports include runtime_metadata for round-tripping runtime metadata not represented by simpler source fields. Treat that table as preserved compatibility/extension data. Existing TOML is patched with toml_edit, retaining unknown keys and comments where its representation permits. Unchanged Markdown bodies retain their bytes. This is not a claim that all modified TOML bytes stay identical.

App saves accept a database revision and source jobs together. File jobs verify expected bytes and retain failed/conflicted work. External scans compile the full affected directory, validate references, and three-way merge against the synchronized baseline. Invalid files remain untouched. Overlapping changes get an explicit preview; stale previews are rejected. File deletion is accepted only if the whole resulting pack remains valid. Removed managed documents are recoverable in .concept-trash.

The current adapter rescans on focus and every five seconds. A native debounced watcher, job cancellation and exclusive cross-process workspace leasing remain release work. Keep sources and migration backups until you have checked representative content.

Use Export editable source into an empty directory for a portable recovery copy. Copy note/system creates new identities in the destination pack, remaps internal references, retains media bytes and excludes study history. Links outside the selected copy are omitted and counted.

## Headless tools

```sh
cargo run -p concept-pack --bin concept-pack -- validate tests/fixtures/space
cargo test --workspace
```

These commands run the pack compiler and tests. They do not launch Tauri.
