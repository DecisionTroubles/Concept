#!/usr/bin/env node
const fs = require('node:fs')
const version = process.argv[2]
if (!/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-[0-9A-Za-z.-]+)?$/.test(version ?? '')) {
  console.error('Usage: pnpm bump <major.minor.patch[-prerelease]>')
  process.exit(1)
}
// Read and validate every target before changing any of them.
const manifest = JSON.parse(fs.readFileSync('package.json', 'utf8'))
const tauri = JSON.parse(fs.readFileSync('src-tauri/tauri.conf.json', 'utf8'))
const cargo = fs.readFileSync('src-tauri/Cargo.toml', 'utf8')
const lock = fs.readFileSync('Cargo.lock', 'utf8')
if (
  !/^version\s*=\s*"[^"]+"/m.test(cargo) ||
  !/(\[\[package\]\]\r?\nname = "tauri-app"\r?\nversion = ")[^"]+"/.test(lock)
)
  throw new Error('Application version targets were not found')
manifest.version = version
tauri.version = version
const outputs = new Map([
  ['package.json', JSON.stringify(manifest, null, 2) + '\n'],
  ['src-tauri/tauri.conf.json', JSON.stringify(tauri, null, 2) + '\n'],
  ['src-tauri/Cargo.toml', cargo.replace(/^version\s*=\s*"[^"]+"/m, 'version = "' + version + '"')],
  ['Cargo.lock', lock.replace(/(\[\[package\]\]\r?\nname = "tauri-app"\r?\nversion = ")[^"]+"/, '$1' + version + '"')],
])
for (const [file, bytes] of outputs) fs.writeFileSync(file, bytes)
console.log('Application version: ' + version)
