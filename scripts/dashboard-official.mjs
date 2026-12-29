// Only the dedicated workflow calls this after package and archive validation.
import assert from 'node:assert/strict'
import { readFileSync, writeFileSync } from 'node:fs'
import { execFileSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import { join } from 'node:path'
import { repository, version } from './dashboard-config.mjs'
import { parseStrictBuildInfo, sha256, validateSha256File } from './nk-archive-verify.mjs'

export function officialInfo(env, head, text, digest) {
  assert.match(head, /^[0-9a-f]{40}$/)
  assert.match(version, /^\d+\.\d+\.\d+$/)
  const ref = 'refs/heads/main'
  const workflow = repository + '/.github/workflows/dashboard-local.yml@' + ref
  for (const [key, expected] of Object.entries({
    GITHUB_ACTIONS: 'true', NK_RUNNER_ENVIRONMENT: 'github-hosted',
    GITHUB_REPOSITORY: repository, GITHUB_WORKFLOW_REF: workflow,
    GITHUB_WORKFLOW_SHA: head, GITHUB_EVENT_NAME: 'workflow_dispatch',
    GITHUB_REF: ref, GITHUB_SHA: head,
  })) assert.equal(env[key], expected, key)
  const info = parseStrictBuildInfo(Buffer.from(text))
  for (const [key, expected] of Object.entries({
    repository, version, checkout_head: head, event_sha: head, ref,
    event_name: 'local', distributable: 'false', distribution_channel: 'stable',
    dist_zip_name: 'nodekeep-dist.zip', dist_zip_sha256: digest, distribution_note: 'Internal verification only',
  })) assert.equal(info.get(key), expected, key)
  info.set('event_name', env.GITHUB_EVENT_NAME)
  info.set('distributable', 'true')
  info.set('distribution_note', 'Stable main build. Publication requires independent review and approval.')
  return Array.from(info, ([k, v]) => k + '=' + v + '\n').join('')
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const dir = process.argv[2]
  const head = execFileSync('git', ['rev-parse', 'HEAD'], {encoding:'utf8'}).trim()
  const path = join(dir, 'dist-build-info.txt')
  const digest = sha256(readFileSync(join(dir, 'nodekeep-dist.zip')))
  assert.equal(validateSha256File(readFileSync(join(dir, 'nodekeep-dist.zip.sha256')), 'nodekeep-dist.zip'), digest)
  const text = officialInfo(process.env, head, readFileSync(path, 'utf8'), digest)
  writeFileSync(path, text)
}
