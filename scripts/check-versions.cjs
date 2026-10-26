const fs = require('node:fs')
const version = JSON.parse(fs.readFileSync('package.json', 'utf8')).version
const tauri = JSON.parse(fs.readFileSync('src-tauri/tauri.conf.json', 'utf8')).version
const cargo = fs.readFileSync('src-tauri/Cargo.toml', 'utf8').match(/^version\s*=\s*"([^"]+)"/m)?.[1]
if (version !== tauri || version !== cargo) {
  console.error(`Application versions differ: package=${version}, Tauri=${tauri}, Rust=${cargo}`)
  process.exitCode = 1
} else console.log(`Application versions agree: ${version}`)
