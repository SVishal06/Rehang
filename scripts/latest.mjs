// Writes latest.json, the file the app reads to find out about a new version.
// node scripts/latest.mjs <folder with the installer and its .sig> <address the installer is served from>
import { readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const [dir, base] = process.argv.slice(2)
const version = process.env.APP_VERSION ?? JSON.parse(readFileSync('package.json', 'utf8')).version
const sig = readdirSync(dir).find((f) => f.endsWith('.exe.sig') && f.includes(`_${version}_`))
if (!sig) throw new Error(`No signed installer for ${version} in ${dir}`)
writeFileSync(join(dir, 'latest.json'), JSON.stringify({
  version,
  pub_date: new Date().toISOString(),
  platforms: { 'windows-x86_64': { signature: readFileSync(join(dir, sig), 'utf8'), url: `${base}/${sig.slice(0, -4)}` } }
}, null, 2))
console.log(`latest.json written for ${version}`)
