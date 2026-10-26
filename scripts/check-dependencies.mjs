import fs from 'node:fs'
import path from 'node:path'
import { createHash } from 'node:crypto'

// Read public dependency metadata only. Never execute downloaded package code.
const npm = []
const lock = fs.readFileSync('pnpm-lock.yaml', 'utf8')
let inPackages = false
for (const line of lock.split(/\r?\n/)) {
  if (/^packages:/.test(line)) {
    inPackages = true
    continue
  }
  if (/^[^\s#]/.test(line)) inPackages = false
  if (!inPackages) continue
  const match = line.match(/^  '?(.+)@([^@()':]+)'?:\s*$/)
  if (match) npm.push({ name: match[1], version: match[2], ecosystem: 'npm' })
}
const crates = fs
  .readFileSync('Cargo.lock', 'utf8')
  .split('[[package]]')
  .slice(1)
  .flatMap(block => {
    const name = block.match(/^name = "([^"]+)"/m)?.[1]
    const version = block.match(/^version = "([^"]+)"/m)?.[1]
    const source = block.match(/^source = "([^"]+)"/m)?.[1]
    if (!name || !version || !source) return []
    if (source !== 'registry+https://github.com/rust-lang/crates.io-index')
      throw new Error(`Unexpected Cargo source: ${name}`)
    if (!/^checksum = "[a-f0-9]{64}"/m.test(block)) throw new Error(`Missing checksum: ${name}@${version}`)
    return [{ name, version, ecosystem: 'crates.io' }]
  })
if (/\b(?:tarball:|git\+ssh:|git\+https:)/.test(lock))
  throw new Error('Review non-registry dependencies before installing')
const packages = [
  ...new Map([...npm, ...crates].map(pkg => [`${pkg.ecosystem}:${pkg.name}@${pkg.version}`, pkg])).values(),
]
if (!npm.length || !crates.length) throw new Error('Dependency enumeration failed')
const digest = file => createHash('sha256').update(fs.readFileSync(file)).digest('hex')
const report = {
  lockfiles: { npm: digest('pnpm-lock.yaml'), cargo: digest('Cargo.lock') },
  checkedAt: new Date().toISOString(),
  packageCount: packages.length,
  malware: [],
  advisories: 0,
  lifecycleScripts: [],
  registryChecks: [],
}
for (let offset = 0; offset < packages.length; offset += 100) {
  const batch = packages.slice(offset, offset + 100)
  const response = await fetch('https://api.osv.dev/v1/querybatch', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({
      queries: batch.map(({ name, version, ecosystem }) => ({ package: { name, ecosystem }, version })),
    }),
    signal: AbortSignal.timeout(60000),
  })
  if (!response.ok) throw new Error(`OSV unavailable: ${response.status}; review incomplete`)
  const { results } = await response.json()
  if (results?.length !== batch.length) throw new Error('Incomplete OSV response')
  results.forEach((result, index) => {
    if (result.next_page_token) throw new Error(`OSV pagination requires review: ${batch[index].name}`)
    report.advisories += result.vulns?.length ?? 0
    for (const advisory of result.vulns ?? [])
      if (advisory.id.startsWith('MAL-')) report.malware.push({ ...batch[index], advisory: advisory.id })
  })
  console.log(`OSV checked ${Math.min(offset + 100, packages.length)}/${packages.length}`)
}
// Verify the actual direct versions against public npm registry integrity metadata.
const manifest = JSON.parse(fs.readFileSync('package.json', 'utf8'))
for (const name of Object.keys({ ...manifest.dependencies, ...manifest.devDependencies })) {
  const installed = JSON.parse(fs.readFileSync(path.join('node_modules', name, 'package.json'), 'utf8'))
  const response = await fetch(`https://registry.npmjs.org/${encodeURIComponent(name)}/${installed.version}`, {
    signal: AbortSignal.timeout(30000),
  })
  if (!response.ok) throw new Error(`Cannot verify registry metadata for ${name}@${installed.version}`)
  const metadata = await response.json()
  const key = `${name}@${installed.version}`
  const header = `  '${key}':`
  const plainHeader = `  ${key}:`
  const section = lock.split(/\r?\n/).findIndex(line => line === header || line === plainHeader)
  const integrity = lock
    .split(/\r?\n/)
    .slice(section + 1, section + 4)
    .join('\n')
    .match(/integrity: ([^}\s]+)/)?.[1]
  if (section < 0 || !integrity || integrity !== metadata.dist?.integrity)
    throw new Error(`Registry integrity mismatch: ${key}`)
  report.registryChecks.push({
    name,
    version: installed.version,
    integrityVerified: true,
    signed: Boolean(metadata.dist?.signatures?.length),
    provenance: Boolean(metadata.dist?.attestations),
  })
}
const activeNpm = new Set(npm.map(pkg => pkg.name + '@' + pkg.version))
const seenScripts = new Set()
for (const dir of fs.readdirSync('node_modules/.pnpm')) {
  const root = path.join('node_modules/.pnpm', dir, 'node_modules')
  if (!fs.existsSync(root)) continue
  for (const entry of fs.readdirSync(root, { withFileTypes: true })) {
    if (entry.isSymbolicLink()) continue
    const candidates =
      entry.name.startsWith('@') && entry.isDirectory()
        ? fs.readdirSync(path.join(root, entry.name)).map(name => path.join(root, entry.name, name, 'package.json'))
        : [path.join(root, entry.name, 'package.json')]
    for (const candidate of candidates) {
      if (!fs.existsSync(candidate)) continue
      const pkg = JSON.parse(fs.readFileSync(candidate, 'utf8'))
      const identity = pkg.name + '@' + pkg.version
      if (!activeNpm.has(identity) || seenScripts.has(identity)) continue
      seenScripts.add(identity)
      const scripts = Object.fromEntries(
        Object.entries(pkg.scripts ?? {}).filter(([key]) => ['preinstall', 'install', 'postinstall'].includes(key))
      )
      if (Object.keys(scripts).length) report.lifecycleScripts.push({ name: pkg.name, version: pkg.version, scripts })
    }
  }
}
const allowedScripts = new Map([
  ['esbuild@0.27.7', { postinstall: 'node install.js' }],
  ['vue-demi@0.14.10', { postinstall: 'node -e "try{require(\'./scripts/postinstall.js\')}catch(e){}"' }],
])
report.unreviewedScripts = report.lifecycleScripts.filter(
  pkg => JSON.stringify(allowedScripts.get(pkg.name + '@' + pkg.version)) !== JSON.stringify(pkg.scripts)
)
fs.mkdirSync('reports', { recursive: true })
fs.writeFileSync('reports/dependency-review.json', JSON.stringify(report, null, 2) + '\n')
console.log(
  JSON.stringify({
    packages: report.packageCount,
    knownMaliciousMatches: report.malware.length,
    advisoryMatches: report.advisories,
    verifiedDirectPackages: report.registryChecks.length,
    lifecycleScripts: report.lifecycleScripts.length,
  })
)
if (report.unreviewedScripts.length) {
  console.error('Unreviewed dependency lifecycle scripts')
  process.exitCode = 1
}
if (report.malware.length) {
  console.error(JSON.stringify(report.malware))
  process.exitCode = 1
}
