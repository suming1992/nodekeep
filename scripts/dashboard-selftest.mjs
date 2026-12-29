import assert from 'node:assert/strict'
import { readFileSync, mkdtempSync, writeFileSync, rmSync, copyFileSync } from 'node:fs'
import { join } from 'node:path'
import { tmpdir } from 'node:os'
import { officialInfo } from './dashboard-official.mjs'
import { repository, notices } from './dashboard-config.mjs'
import { parseStrictBuildInfo, runArchiveCli, sha256 } from './nk-archive-verify.mjs'

const dir = process.argv[2]
const name = 'nodekeep-dist.zip'
const zip = join(dir, name)
const digest = sha256(readFileSync(zip))
const text = readFileSync(join(dir, 'dist-build-info.txt'), 'utf8')
const info = parseStrictBuildInfo(Buffer.from(text))
assert.equal(info.get('distributable'), 'false')
assert.equal(info.get('event_name'), 'local')
const head = info.get('checkout_head')
const ref = 'refs/heads/main'
const env = {
  GITHUB_ACTIONS: 'true', NK_RUNNER_ENVIRONMENT: 'github-hosted',
  GITHUB_REPOSITORY: repository, GITHUB_EVENT_NAME: 'workflow_dispatch',
  GITHUB_WORKFLOW_REF: repository + '/.github/workflows/dashboard-local.yml@' + ref,
  GITHUB_WORKFLOW_SHA: head, GITHUB_REF: ref, GITHUB_SHA: head,
}
const mainText = text.replace(/^ref=.*$/m, 'ref=' + ref)
const result = officialInfo(env, head, mainText, digest)
assert.match(result, /^distributable=true$/m)
for (const key of Object.keys(env)) {
  assert.throws(() => officialInfo({...env, [key]: 'other'}, head, mainText, digest))
}
for (const field of ['ref','version','repository','dist_zip_name','dist_zip_sha256','distribution_channel','checkout_head','event_sha']) {
  assert.throws(() => officialInfo(env, head, mainText.replace(new RegExp('^' + field + '=', 'm'), field + '=wrong'), digest))
}
assert.throws(() => officialInfo(env, head, result, digest))
console.log('Local false, simulated hosted main true, wrong context and metadata rejected')
const tmp = mkdtempSync(join(tmpdir(), 'dashboard-check-'))
try {
  const expected = join(tmp, 'notices')
  writeFileSync(expected, notices(readFileSync('app-rust/b/web/THIRD_PARTY_NOTICES.md')))
  const sink = { write() {} }
  const run = (file, sha) => runArchiveCli(['verify-dashboard', '--zip', file, '--sha256-file', sha,
    '--expected-dir', join(dir, 'dist'), '--license', 'LICENSE', '--notices', expected],
    { stdout: sink, stderr: sink })
  assert.equal(run(zip, zip + '.sha256'), 0)
  const old = join(tmp, 'dist.zip')
  copyFileSync(zip, old)
  copyFileSync(zip + '.sha256', old + '.sha256')
  assert.equal(run(old, zip + '.sha256'), 1)
  assert.equal(run(zip, old + '.sha256'), 1)
  writeFileSync(old + '.sha256', digest + '  dist.zip\n')
  assert.equal(run(old, old + '.sha256'), 1)
  const wrong = join(tmp, name + '.sha256')
  copyFileSync(old + '.sha256', wrong)
  assert.equal(run(zip, wrong), 1)
  writeFileSync(wrong, '0'.repeat(64) + '  ' + name + '\n')
  assert.equal(run(zip, wrong), 1)
  console.log('v4 archive passed, old names, wrong checksum name and digest rejected')
} finally {
  rmSync(tmp, {recursive: true, force: true})
}
