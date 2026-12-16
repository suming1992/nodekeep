#!/usr/bin/env node
// NodeKeep manual-approval release preflight + publish.
//
// Job split in .github/workflows/release.yml:
//   preflight (read-only, no environment): resolve and lock the exact repository,
//     main SHA, Verify NodeKeep workflow path/identity/blob, run id+attempt, artifact
//     id/outer digest, the three independently supplied asset SHA-256 values, fixed
//     tracked release-notes file and two license/notice blobs. Writes outputs + a human
//     approval summary. Never mutates GitHub.
//   publish (protected environment "release", contents:write + actions:read): reads
//     only the locked preflight outputs (mapped through jobs.preflight.outputs to
//     LOCKED_* env), re-verifies everything by API/artifact ID,
//     re-checks main before the first write, then creates tag, draft release (using
//     the unique ID from the creation response), uploads missing expected assets only
//     via the draft's validated HTTPS uploads.github.com upload_url template, does a
//     final complete main/tag/release/assets re-read before PATCH, and publishes by
//     release ID. Interrupted publishes resume only by retrying this job with the same
//     preflight lock; conflicts or drift fail closed and never overwrite/delete objects.
//
// Pure Node built-ins; no npm dependencies, no rebuild commands. Offline selftest uses
// an injected local HTTP API server via --offline-api-base (only with NK_OFFLINE_SELFTEST=1).
import { appendFileSync, lstatSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import {
  gitBlobSha1,
  parseStrictBuildInfo,
  sha256,
  validateDistZip,
  validateOuterArtifactZip,
  validateReleaseNotes,
  validateSha256File,
} from './nk-archive-verify.mjs'

export const TARGET_REPOSITORY = 'suming1992/nodekeep'
export const WORKFLOW_PATH = '.github/workflows/verify.yml'
export const WORKFLOW_NAME = 'Verify NodeKeep'
export const ARTIFACT_PREFIX = 'nodekeep-dist-'
export const NOTES_PATH = 'docs/release-notes.md'
export const LICENSE_PATH = 'LICENSE'
export const NOTICES_PATH = 'public/THIRD_PARTY_NOTICES.md'
export const DEFAULT_API_BASE = 'https://api.github.com'
export const REQUIRED_BUILD_INFO_KEYS = [
  'package_name',
  'checkout_head',
  'short_sha',
  'event_sha',
  'pr_head',
  'ref',
  'event_name',
  'version',
  'dist_file_count',
  'license_sha256',
  'third_party_notices_sha256',
  'dist_manifest_sha256',
  'dist_zip_sha256',
  'distributable',
  'distribution_note',
]
export const ARTIFACT_FILES = ['dist.zip', 'dist.zip.sha256', 'dist-build-info.txt']
export const LOCKED_OUTPUT_KEYS = [
  'target_repository',
  'main_sha',
  'tag',
  'package_name',
  'version',
  'release_title',
  'verify_workflow_id',
  'verify_workflow_path',
  'verify_workflow_blob_sha',
  'verify_workflow_sha256',
  'verify_run_id',
  'verify_run_attempt',
  'verify_run_url',
  'verify_artifact_id',
  'verify_artifact_name',
  'verify_artifact_outer_digest',
  'verify_artifact_size',
  'expected_dist_sha256',
  'expected_sha256_file_sha256',
  'expected_build_info_sha256',
  'notes_path',
  'notes_blob_sha',
  'notes_sha256',
  'license_sha256',
  'third_party_notices_sha256',
  'dist_file_count',
  'dist_manifest_sha256',
  'approval_record',
  'target_commitish',
]
export const INPUT_ENV_KEYS = [
  'VERIFY_RUN_ID',
  'VERIFY_RUN_ATTEMPT',
  'EXPECTED_DIST_SHA256',
  'EXPECTED_SHA256_FILE_SHA256',
  'EXPECTED_BUILD_INFO_SHA256',
  'CONFIRM_REPOSITORY',
  'CONFIRM_TAG',
  'CONFIRM_SHA',
  'APPROVAL_RECORD',
]
export const ALLOWED_UPLOAD_HOST = 'uploads.github.com'
export const UPLOAD_TEMPLATE_SUFFIX = '{?name,label}'

export class ReleaseError extends Error {
  constructor(message) {
    super(message)
    this.name = 'ReleaseError'
  }
}

const fail = (message) => {
  throw new ReleaseError(message)
}
const assert = (cond, message) => {
  if (!cond) fail(message)
}
const isPositiveInt = (v) => typeof v === 'number' && Number.isSafeInteger(v) && v > 0
const isPositiveIntString = (v) => typeof v === 'string' && /^[1-9][0-9]{0,19}$/.test(v)
const isFullSha = (v) => typeof v === 'string' && /^[0-9a-f]{40}$/.test(v)
const isHex64 = (v) => typeof v === 'string' && /^[0-9a-f]{64}$/.test(v)
const isBlobSha = (v) => typeof v === 'string' && /^[0-9a-f]{40}$/.test(v)
const utf8Fatal = new TextDecoder('utf-8', { fatal: true })

function decodeUtf8(buf, what) {
  try {
    return utf8Fatal.decode(buf)
  } catch {
    fail(`${what} is not valid UTF-8`)
  }
}

function safeUrl(raw) {
  try {
    const u = new URL(raw)
    return `${u.protocol}//${u.host}${u.pathname}`
  } catch {
    return '[invalid-url]'
  }
}

const normalizeReleaseBody = (text) =>
  text
    .replace(/\r\n/g, '\n')
    .replace(/[ \t]+$/gm, '')
    .replace(/\n+$/, '')

function validateApprovalRecord(v) {
  assert(
    typeof v === 'string' && v.length >= 4 && v.length <= 256,
    'approval_record must be 4..256 characters',
  )
  assert(v.trim() === v, 'approval_record must not have leading/trailing whitespace')
  assert(
    !/[\u0000-\u001f\u007f-\u009f\u200b-\u200f\u202a-\u202e\u2060-\u206f\ufeff]/.test(v),
    'approval_record contains forbidden control characters',
  )
  assert(
    !/\s{2,}|[\r\n\t]/.test(v),
    'approval_record must be a single line without tabs or repeated spaces',
  )
}

function validateInputStrings(env) {
  const get = (key) => {
    const v = env[key]
    assert(typeof v === 'string' && v.length > 0, `missing required input/env ${key}`)
    assert(!/[\u0000-\u001f\u007f-\u009f]/.test(v), `${key} contains control characters`)
    return v
  }
  const inputs = {
    verify_run_id: get('VERIFY_RUN_ID'),
    verify_run_attempt: get('VERIFY_RUN_ATTEMPT'),
    expected_dist_sha256: get('EXPECTED_DIST_SHA256'),
    expected_sha256_file_sha256: get('EXPECTED_SHA256_FILE_SHA256'),
    expected_build_info_sha256: get('EXPECTED_BUILD_INFO_SHA256'),
    confirm_repository: get('CONFIRM_REPOSITORY'),
    confirm_tag: get('CONFIRM_TAG'),
    confirm_sha: get('CONFIRM_SHA'),
    approval_record: get('APPROVAL_RECORD'),
  }
  assert(
    isPositiveIntString(inputs.verify_run_id),
    'verify_run_id must be a positive integer string',
  )
  assert(
    isPositiveIntString(inputs.verify_run_attempt),
    'verify_run_attempt must be a positive integer string',
  )
  for (const k of [
    'expected_dist_sha256',
    'expected_sha256_file_sha256',
    'expected_build_info_sha256',
  ]) {
    assert(isHex64(inputs[k]), `${k} must be 64 lowercase hex characters`)
  }
  assert(
    inputs.confirm_repository === TARGET_REPOSITORY,
    `confirm_repository must equal ${TARGET_REPOSITORY}`,
  )
  assert(isFullSha(inputs.confirm_sha), 'confirm_sha must be a full 40-character lowercase SHA')
  assert(
    /^v\d+\.\d+\.\d+([.-][0-9A-Za-z.-]+)?$/.test(inputs.confirm_tag),
    'confirm_tag must look like vX.Y.Z',
  )
  validateApprovalRecord(inputs.approval_record)
  return inputs
}

function validateGitHubEnv(env, inputs) {
  assert(
    env.GITHUB_REPOSITORY === TARGET_REPOSITORY,
    `repository must be ${TARGET_REPOSITORY} (renamed export); refusing misnamed release`,
  )
  assert(
    env.GITHUB_EVENT_NAME === 'workflow_dispatch',
    'release must be triggered by workflow_dispatch',
  )
  assert(env.GITHUB_REF === 'refs/heads/main', 'release workflow must run on refs/heads/main only')
  assert(isFullSha(env.GITHUB_SHA), 'GITHUB_SHA must be a full 40-character lowercase SHA')
  assert(inputs.confirm_sha === env.GITHUB_SHA, 'confirm_sha must equal GITHUB_SHA')
  return {
    repository: env.GITHUB_REPOSITORY,
    eventName: env.GITHUB_EVENT_NAME,
    ref: env.GITHUB_REF,
    sha: env.GITHUB_SHA,
    runId: Number(inputs.verify_run_id),
    runAttempt: Number(inputs.verify_run_attempt),
    apiBase: env.NK_API_BASE || DEFAULT_API_BASE,
    token: env.GH_TOKEN || env.GITHUB_TOKEN,
    outputFile: env.GITHUB_OUTPUT,
    summaryFile: env.GITHUB_STEP_SUMMARY,
    serverUrl: env.GITHUB_SERVER_URL || 'https://github.com',
  }
}

function readRegularFile(repoRoot, relPath) {
  assert(
    !relPath.startsWith('/') && !relPath.includes('..') && !relPath.includes('\\'),
    `unsafe fixed path: ${relPath}`,
  )
  const abs = resolve(repoRoot, relPath)
  assert(
    abs.startsWith(resolve(repoRoot) + '\\') || abs.startsWith(resolve(repoRoot) + '/'),
    `path escapes repository: ${relPath}`,
  )
  const st = lstatSync(abs)
  assert(st.isFile() && !st.isSymbolicLink(), `${relPath} must be a regular file (not a symlink)`)
  return readFileSync(abs)
}

function readLocalPackage(repoRoot) {
  let pkg
  try {
    pkg = JSON.parse(decodeUtf8(readRegularFile(repoRoot, 'package.json'), 'package.json'))
  } catch (e) {
    if (e instanceof ReleaseError) throw e
    fail('package.json is not valid JSON')
  }
  assert(pkg.name === 'nodekeep', 'package.json name must be nodekeep')
  assert(
    typeof pkg.version === 'string' && /^\d+\.\d+\.\d+([.-][0-9A-Za-z.-]+)?$/.test(pkg.version),
    'package.json version is invalid',
  )
  return pkg
}

// Validate a release object's upload_url template before any asset upload:
// production requires https://uploads.github.com/repos/<target repo>/releases/<draft id>/assets{?name,label};
// offline selftest may point only at the explicitly supplied mock upload origin.
export function validateUploadUrlTemplate(
  uploadUrl,
  { repo, releaseId, offlineTest = false, allowedUploadOrigin = null } = {},
) {
  assert(
    typeof repo === 'string' && /^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/.test(repo),
    'invalid repository for upload_url validation',
  )
  assert(isPositiveInt(releaseId), 'invalid release id for upload_url validation')
  assert(
    typeof uploadUrl === 'string' && uploadUrl.length > 0,
    'release upload_url missing; refusing asset upload',
  )
  assert(
    uploadUrl.endsWith(UPLOAD_TEMPLATE_SUFFIX),
    `release upload_url must end with template ${UPLOAD_TEMPLATE_SUFFIX}`,
  )
  const base = uploadUrl.slice(0, -UPLOAD_TEMPLATE_SUFFIX.length)
  assert(!/[{}]/.test(base), 'release upload_url contains unexpected template braces')
  let u
  try {
    u = new URL(base)
  } catch {
    fail('release upload_url is not a valid URL')
  }
  assert(!u.username && !u.password, 'release upload_url must not contain credentials')
  assert(
    u.search === '' && u.hash === '',
    'release upload_url template must not contain query or fragment',
  )
  if (offlineTest) {
    assert(
      typeof allowedUploadOrigin === 'string' && allowedUploadOrigin.length > 0,
      'offline allowed upload origin missing',
    )
    let allowed
    try {
      allowed = new URL(allowedUploadOrigin)
    } catch {
      fail('offline allowed upload origin is invalid')
    }
    assert(
      (allowed.protocol === 'http:' || allowed.protocol === 'https:') &&
        allowed.pathname === '/' &&
        !allowed.search &&
        !allowed.hash &&
        !allowed.username &&
        !allowed.password,
      'offline allowed upload origin must be scheme://host[:port]',
    )
    assert(
      u.protocol === allowed.protocol && u.host === allowed.host,
      `release upload_url does not match allowed upload origin ${allowed.origin}`,
    )
  } else {
    assert(
      u.protocol === 'https:' && u.host === ALLOWED_UPLOAD_HOST,
      `release upload_url must target https://${ALLOWED_UPLOAD_HOST}`,
    )
  }
  assert(
    u.pathname === `/repos/${repo}/releases/${releaseId}/assets`,
    'release upload_url repository/release/path mismatch',
  )
  return `${u.protocol}//${u.host}${u.pathname}${UPLOAD_TEMPLATE_SUFFIX}`
}

export function expandAssetUploadUrl(uploadTemplate, assetName) {
  assert(
    typeof uploadTemplate === 'string' && uploadTemplate.endsWith(UPLOAD_TEMPLATE_SUFFIX),
    'invalid upload template for asset',
  )
  assert(
    typeof assetName === 'string' && assetName.length > 0 && assetName.length <= 128,
    'invalid asset name',
  )
  assert(
    !/[\u0000-\u001f\u007f-\u009f/\\]/.test(assetName) && assetName !== '.' && assetName !== '..',
    'asset name contains forbidden characters',
  )
  return uploadTemplate.replace(UPLOAD_TEMPLATE_SUFFIX, `?name=${encodeURIComponent(assetName)}`)
}

class GitHubApi {
  constructor({ baseUrl, token, io, offlineTest = false, allowedUploadOrigin = null }) {
    assert(typeof baseUrl === 'string' && baseUrl.length > 0, 'API base URL missing')
    if (baseUrl !== DEFAULT_API_BASE) {
      assert(offlineTest === true, 'non-default API base is allowed only for offline selftest')
    }
    assert(
      typeof token === 'string' && token.length > 0,
      'GitHub token missing (GH_TOKEN/GITHUB_TOKEN)',
    )
    this.baseUrl = baseUrl.replace(/\/$/, '')
    this.token = token
    this.io = io
    this.offlineTest = offlineTest
    if (offlineTest) {
      assert(
        typeof allowedUploadOrigin === 'string' && allowedUploadOrigin.length > 0,
        'offline selftest requires an explicit allowed upload origin',
      )
    }
    this.allowedUploadOrigin = allowedUploadOrigin
    this.requestLog = []
  }

  safeErrorText(text) {
    let s = String(text || '')
    if (this.token) s = s.split(this.token).join('[redacted-token]')
    s = s.replace(/https?:\/\/[^\s"']+/g, (u) => safeUrl(u))
    return s.slice(0, 500)
  }

  async rawFetch(url, { method = 'GET', headers = {}, body, redirect = 'manual' } = {}) {
    try {
      return await fetch(url, {
        method,
        headers,
        body,
        redirect,
        signal: AbortSignal.timeout(60_000),
      })
    } catch (e) {
      fail(`${method} ${safeUrl(url)} request failed: ${this.safeErrorText(e?.message || e)}`)
    }
  }

  async request(method, path, { body, headers = {}, expected = [200], allow404 = false } = {}) {
    const url =
      path.startsWith('http://') || path.startsWith('https://') ? path : `${this.baseUrl}${path}`
    const reqHeaders = {
      Authorization: `Bearer ${this.token}`,
      Accept: 'application/vnd.github+json',
      'X-GitHub-Api-Version': '2022-11-28',
      'User-Agent': 'NodeKeep-Release-Workflow',
      ...headers,
    }
    let payload
    if (body !== undefined) {
      if (Buffer.isBuffer(body)) {
        payload = body
      } else {
        payload = JSON.stringify(body)
        reqHeaders['Content-Type'] = 'application/json'
      }
    }
    const res = await this.rawFetch(url, {
      method,
      headers: reqHeaders,
      body: payload,
      redirect: 'manual',
    })
    this.requestLog.push({ method, url: safeUrl(url), status: res.status })
    if (allow404 && res.status === 404) return { status: 404, data: null }
    if (!expected.includes(res.status)) {
      let detail = ''
      try {
        detail = this.safeErrorText(await res.text())
      } catch {
        detail = ''
      }
      fail(`${method} ${safeUrl(url)} returned HTTP ${res.status}${detail ? `: ${detail}` : ''}`)
    }
    const ct = res.headers.get('content-type') || ''
    if (ct.includes('json')) {
      let data
      try {
        data = await res.json()
      } catch {
        fail(`${method} ${safeUrl(url)} returned invalid JSON`)
      }
      return { status: res.status, data }
    }
    return { status: res.status, data: null, res }
  }

  async get(path, opts = {}) {
    return this.request('GET', path, opts)
  }
  async post(path, body, opts = {}) {
    return this.request('POST', path, { ...opts, body, expected: opts.expected || [200, 201] })
  }
  async patch(path, body, opts = {}) {
    return this.request('PATCH', path, { ...opts, body, expected: opts.expected || [200] })
  }
  async getOptional404(path) {
    return this.get(path, { allow404: true, expected: [200] })
  }

  async getMainSha(repo) {
    const r = await this.get(`/repos/${repo}/git/ref/heads/main`)
    const sha = r.data?.object?.sha
    assert(isFullSha(sha), 'main ref payload missing full SHA')
    return sha
  }

  async getTagRef(repo, tag) {
    const r = await this.getOptional404(`/repos/${repo}/git/ref/tags/${encodeURIComponent(tag)}`)
    if (r.status === 404) return null
    assert(r.data?.ref === `refs/tags/${tag}`, 'tag ref payload has unexpected ref name')
    return r.data
  }

  async listReleases(repo) {
    const all = []
    for (let page = 1; page <= 20; page++) {
      const r = await this.get(`/repos/${repo}/releases?per_page=100&page=${page}`)
      assert(Array.isArray(r.data), 'releases payload is not an array')
      all.push(...r.data)
      if (r.data.length < 100) return all
    }
    fail('too many releases to inspect safely')
  }

  async getReleaseById(repo, id) {
    const r = await this.get(`/repos/${repo}/releases/${id}`)
    assert(isPositiveInt(r.data?.id) && r.data.id === id, 'release response id mismatch')
    return r.data
  }

  validateReleaseUploadUrl(rel, repo, expectedReleaseId) {
    return validateUploadUrlTemplate(rel?.upload_url, {
      repo,
      releaseId: expectedReleaseId,
      offlineTest: this.offlineTest,
      allowedUploadOrigin: this.allowedUploadOrigin,
    })
  }

  async uploadReleaseAsset({ repo, releaseId, uploadTemplate, asset }) {
    const template = validateUploadUrlTemplate(uploadTemplate, {
      repo,
      releaseId,
      offlineTest: this.offlineTest,
      allowedUploadOrigin: this.allowedUploadOrigin,
    })
    const url = expandAssetUploadUrl(template, asset.name)
    const contentType = asset.name === 'dist.zip' ? 'application/zip' : 'text/plain; charset=utf-8'
    const res = await this.rawFetch(url, {
      method: 'POST',
      headers: {
        Authorization: `Bearer ${this.token}`,
        Accept: 'application/vnd.github+json',
        'X-GitHub-Api-Version': '2022-11-28',
        'User-Agent': 'NodeKeep-Release-Workflow',
        'Content-Type': contentType,
        'Content-Length': String(asset.bytes.length),
      },
      body: asset.bytes,
      redirect: 'manual',
    })
    this.requestLog.push({ method: 'POST', url: safeUrl(url), status: res.status, kind: 'upload' })
    if ([301, 302, 303, 307, 308].includes(res.status)) {
      fail(
        `release asset upload ${asset.name} returned HTTP ${res.status} redirect; refusing to follow or forward credentials`,
      )
    }
    if (res.status !== 201) {
      let detail = ''
      try {
        detail = this.safeErrorText(await res.text())
      } catch {
        detail = ''
      }
      fail(
        `release asset upload ${asset.name} returned HTTP ${res.status}${detail ? `: ${detail}` : ''}`,
      )
    }
    let data
    try {
      data = await res.json()
    } catch {
      fail(`release asset upload ${asset.name} returned invalid JSON`)
    }
    return data
  }

  async listRunArtifacts(repo, runId) {
    const all = []
    for (let page = 1; page <= 10; page++) {
      const r = await this.get(
        `/repos/${repo}/actions/runs/${runId}/artifacts?per_page=100&page=${page}`,
      )
      assert(Array.isArray(r.data?.artifacts), 'run artifacts payload missing artifacts array')
      all.push(...r.data.artifacts)
      if (r.data.artifacts.length < 100) return all
    }
    fail('too many artifacts to inspect safely')
  }

  async getArtifact(repo, id) {
    const r = await this.get(`/repos/${repo}/actions/artifacts/${id}`)
    assert(r.data?.id === id, 'artifact response id mismatch')
    return r.data
  }

  async downloadArtifactZip(repo, artifactId) {
    assert(isPositiveInt(artifactId), 'invalid artifact id for download')
    const apiPath = `/repos/${repo}/actions/artifacts/${artifactId}/zip`
    const url = `${this.baseUrl}${apiPath}`
    const res = await this.rawFetch(url, {
      headers: {
        Authorization: `Bearer ${this.token}`,
        Accept: 'application/octet-stream',
        'X-GitHub-Api-Version': '2022-11-28',
        'User-Agent': 'NodeKeep-Release-Workflow',
      },
      redirect: 'manual',
    })
    this.requestLog.push({
      method: 'GET',
      url: safeUrl(url),
      status: res.status,
      kind: 'artifact-api',
    })
    let downloadUrl = null
    if ([301, 302, 303, 307, 308].includes(res.status)) {
      downloadUrl = res.headers.get('location')
      assert(downloadUrl, 'artifact download redirect missing Location header')
      // Never log the signed redirect URL/query string.
      if (this.baseUrl === DEFAULT_API_BASE) {
        assert(/^https:\/\//.test(downloadUrl), 'artifact redirect must be HTTPS')
      }
      const res2 = await this.rawFetch(downloadUrl, {
        headers: { 'User-Agent': 'NodeKeep-Release-Workflow' }, // deliberately no Authorization header
        redirect: 'follow',
      })
      this.requestLog.push({
        method: 'GET',
        url: safeUrl(downloadUrl),
        status: res2.status,
        kind: 'artifact-blob',
      })
      if (res2.status !== 200) fail(`artifact download failed with HTTP ${res2.status}`)
      return Buffer.from(await res2.arrayBuffer())
    }
    if (res.status === 200) return Buffer.from(await res.arrayBuffer())
    fail(`artifact download returned HTTP ${res.status}`)
  }

  async getTree(repo, sha) {
    const r = await this.get(`/repos/${repo}/git/trees/${sha}?recursive=1`)
    assert(
      r.data?.truncated === false || r.data?.truncated === undefined,
      'git tree response truncated',
    )
    assert(Array.isArray(r.data?.tree), 'git tree payload missing tree array')
    return r.data.tree
  }

  async getBlob(repo, sha) {
    assert(isBlobSha(sha), 'invalid blob sha')
    const r = await this.get(`/repos/${repo}/git/blobs/${sha}`)
    assert(
      r.data?.encoding === 'base64' && typeof r.data?.content === 'string',
      'blob payload is not base64',
    )
    const content = r.data.content.replace(/\r?\n/g, '')
    const buf = Buffer.from(content, 'base64')
    assert(gitBlobSha1(buf) === sha, 'blob content does not match git blob sha')
    return buf
  }
}

function lockedTrackedBlob(tree, path, label) {
  const matches = tree.filter((e) => e.path === path)
  assert(matches.length === 1, `tracked path missing or duplicated in git tree: ${label} (${path})`)
  const e = matches[0]
  assert(e.type === 'blob', `${label} must be a tracked blob, not ${e.type}`)
  assert(
    e.mode === '100644',
    `${label} must be a regular tracked file (mode 100644), got ${e.mode}`,
  )
  assert(isBlobSha(e.sha), `${label} tree entry missing blob sha`)
  return e
}

async function resolveLockedContent(api, { repo, mainSha, repoRoot }) {
  const tree = await api.getTree(repo, mainSha)
  const notesEntry = lockedTrackedBlob(tree, NOTES_PATH, 'fixed release notes')
  const licenseEntry = lockedTrackedBlob(tree, LICENSE_PATH, 'LICENSE')
  const noticesEntry = lockedTrackedBlob(tree, NOTICES_PATH, 'third-party notices')
  const verifyWorkflowEntry = lockedTrackedBlob(tree, WORKFLOW_PATH, 'verify workflow')
  const [notesBlob, licenseBuf, noticesBuf, workflowBlob] = await Promise.all([
    api.getBlob(repo, notesEntry.sha),
    api.getBlob(repo, licenseEntry.sha),
    api.getBlob(repo, noticesEntry.sha),
    api.getBlob(repo, verifyWorkflowEntry.sha),
  ])
  const localNotes = readRegularFile(repoRoot, NOTES_PATH)
  assert(
    localNotes.equals(notesBlob),
    `local ${NOTES_PATH} differs from tracked blob at locked main SHA`,
  )
  const localWorkflow = readRegularFile(repoRoot, WORKFLOW_PATH)
  assert(
    localWorkflow.equals(workflowBlob),
    `local ${WORKFLOW_PATH} differs from tracked blob at locked main SHA`,
  )
  const notesText = validateReleaseNotes(notesBlob)
  const licenseText = decodeUtf8(licenseBuf, 'LICENSE')
  assert(
    licenseText.includes('Copyright 2024 Zephyruso'),
    'LICENSE must retain upstream copyright notice',
  )
  assert(
    licenseText.includes('Permission is hereby granted, free of charge'),
    'LICENSE must retain full MIT text',
  )
  assert(
    licenseText.includes('THE SOFTWARE IS PROVIDED'),
    'LICENSE must retain MIT warranty disclaimer',
  )
  const noticesText = decodeUtf8(noticesBuf, 'THIRD_PARTY_NOTICES.md')
  assert(noticesText.trim().length > 0, 'THIRD_PARTY_NOTICES.md must not be empty')
  return {
    notesEntry,
    licenseEntry,
    noticesEntry,
    verifyWorkflowEntry,
    notesText,
    licenseBuf,
    noticesBuf,
    workflowBlob,
    notesSha256: sha256(notesBlob),
    licenseSha256: sha256(licenseBuf),
    noticesSha256: sha256(noticesBuf),
    workflowSha256: sha256(workflowBlob),
  }
}

function validateRunBase(run, { repo, mainSha, runId, attempt, workflowId, label }) {
  assert(run && typeof run === 'object', `${label} payload is missing`)
  assert(isPositiveInt(run.id) && run.id === runId, `${label}: run id mismatch`)
  assert(
    run.run_attempt === attempt,
    `${label}: run_attempt ${run.run_attempt} differs from locked attempt ${attempt}`,
  )
  assert(isPositiveInt(run.workflow_id), `${label}: workflow_id missing`)
  if (workflowId !== undefined)
    assert(run.workflow_id === workflowId, `${label}: workflow_id mismatch`)
  assert(run.name === WORKFLOW_NAME, `${label}: workflow name must be ${WORKFLOW_NAME}`)
  assert(run.path === WORKFLOW_PATH, `${label}: workflow path must be ${WORKFLOW_PATH}`)
  assert(run.event === 'push', `${label}: event must be push (PR/dispatch runs are not releasable)`)
  assert(run.head_branch === 'main', `${label}: head_branch must be main`)
  assert(run.head_sha === mainSha, `${label}: head_sha must equal locked main SHA`)
  assert(run.repository?.full_name === repo, `${label}: run repository mismatch`)
  assert(run.head_repository?.full_name === repo, `${label}: head repository mismatch`)
  assert(run.status === 'completed', `${label}: run must be completed`)
  assert(run.conclusion === 'success', `${label}: run conclusion must be success`)
  return run.workflow_id
}

async function resolveLockedVerifyRun(api, { repo, mainSha, runId, attempt }) {
  const runRes = await api.get(`/repos/${repo}/actions/runs/${runId}`)
  assert(isPositiveInt(runRes.data?.workflow_id), 'run workflow_id missing')
  const workflowId = runRes.data.workflow_id
  validateRunBase(runRes.data, { repo, mainSha, runId, attempt, label: 'run' })
  const wfRes = await api.get(`/repos/${repo}/actions/workflows/${workflowId}`)
  assert(wfRes.data?.id === workflowId, 'workflow identity id mismatch')
  assert(wfRes.data?.name === WORKFLOW_NAME, `workflow identity name must be ${WORKFLOW_NAME}`)
  assert(wfRes.data?.path === WORKFLOW_PATH, `workflow identity path must be ${WORKFLOW_PATH}`)
  assert(wfRes.data?.state === 'active', 'workflow identity must be active')
  const attemptRes = await api.get(`/repos/${repo}/actions/runs/${runId}/attempts/${attempt}`)
  validateRunBase(attemptRes.data, { repo, mainSha, runId, attempt, workflowId, label: 'attempt' })

  const jobs = []
  for (let page = 1; page <= 10; page++) {
    const r = await api.get(
      `/repos/${repo}/actions/runs/${runId}/attempts/${attempt}/jobs?per_page=100&page=${page}`,
    )
    assert(Array.isArray(r.data?.jobs) && r.data.jobs.length > 0, 'verify attempt jobs missing')
    jobs.push(...r.data.jobs)
    if (r.data.jobs.length < 100) break
  }
  assert(jobs.length > 0, 'verify attempt has no jobs')
  assert(
    jobs.some((j) => /verify/i.test(String(j.name || ''))),
    'verify job not found in attempt',
  )
  let minStart = Infinity
  let maxEnd = -Infinity
  for (const job of jobs) {
    assert(job.run_attempt === attempt, 'job run_attempt mismatch')
    assert(
      job.status === 'completed' && job.conclusion === 'success',
      `attempt job failed or incomplete: ${job.name}`,
    )
    assert(job.head_sha === mainSha, 'attempt job head_sha mismatch')
    const s = Date.parse(job.started_at)
    const e = Date.parse(job.completed_at)
    assert(Number.isFinite(s) && Number.isFinite(e) && e >= s, 'attempt job timestamps invalid')
    minStart = Math.min(minStart, s)
    maxEnd = Math.max(maxEnd, e)
  }

  const artifacts = await api.listRunArtifacts(repo, runId)
  const expectedName = `${ARTIFACT_PREFIX}${mainSha}`
  const matching = artifacts.filter((a) => a?.name === expectedName)
  assert(
    artifacts.length === 1 && matching.length === 1,
    `expected exactly one artifact named ${expectedName} for run ${runId}`,
  )
  const artifact = matching[0]
  assert(isPositiveInt(artifact.id), 'artifact id missing/invalid')
  assert(isPositiveInt(artifact.size_in_bytes), 'artifact size_in_bytes invalid')
  assert(
    typeof artifact.digest === 'string' && /^sha256:[0-9a-f]{64}$/.test(artifact.digest),
    'artifact digest missing/invalid',
  )
  assert(artifact.expired === false, 'artifact is expired')
  assert(artifact.workflow_run?.id === runId, 'artifact workflow_run.id mismatch')
  assert(artifact.workflow_run?.head_sha === mainSha, 'artifact workflow_run.head_sha mismatch')
  assert(
    artifact.workflow_run?.head_branch === 'main',
    'artifact workflow_run.head_branch mismatch',
  )
  const created = Date.parse(artifact.created_at)
  assert(Number.isFinite(created), 'artifact created_at invalid')
  assert(
    created >= minStart && created <= maxEnd + 5 * 60 * 1000,
    'artifact created_at is outside locked attempt window',
  )

  const artifactById = await api.getArtifact(repo, artifact.id)
  assert(artifactById.name === artifact.name, 'artifact-by-id name mismatch')
  assert(artifactById.id === artifact.id, 'artifact-by-id id mismatch')
  assert(artifactById.size_in_bytes === artifact.size_in_bytes, 'artifact-by-id size mismatch')
  assert(artifactById.digest === artifact.digest, 'artifact-by-id digest mismatch')
  assert(artifactById.expired === false, 'artifact-by-id expired')
  assert(
    artifactById.workflow_run?.id === runId && artifactById.workflow_run?.head_sha === mainSha,
    'artifact-by-id binding mismatch',
  )
  assert(artifactById.created_at === artifact.created_at, 'artifact-by-id created_at mismatch')

  return {
    workflowId,
    runUrl: runRes.data.html_url || null,
    runAttemptUrl: attemptRes.data.html_url || runRes.data.html_url || null,
    artifact,
    artifactByName: artifact,
    attemptWindow: { minStart, maxEnd },
  }
}

function validateArtifactFiles(
  outerFiles,
  { mainSha, mainRef, pkg, expected, licenseBuf, noticesBuf },
) {
  const {
    expected_dist_sha256: expDist,
    expected_sha256_file_sha256: expShaFile,
    expected_build_info_sha256: expInfo,
  } = expected
  const distZip = outerFiles.get('dist.zip')
  const shaFile = outerFiles.get('dist.zip.sha256')
  const buildInfo = outerFiles.get('dist-build-info.txt')
  assert(
    sha256(shaFile) === expShaFile,
    'dist.zip.sha256 SHA-256 differs from independent expected digest',
  )
  assert(
    sha256(buildInfo) === expInfo,
    'dist-build-info.txt SHA-256 differs from independent expected digest',
  )
  const declared = validateSha256File(shaFile, 'dist.zip')
  const actualZipSha = sha256(distZip)
  assert(declared === actualZipSha, 'dist.zip.sha256 does not match dist.zip content')
  assert(actualZipSha === expDist, 'dist.zip SHA-256 differs from independent expected digest')
  const info = parseStrictBuildInfo(buildInfo)
  const expectedKeys = [...REQUIRED_BUILD_INFO_KEYS].sort()
  const actualKeys = [...info.keys()].sort()
  assert(
    expectedKeys.length === actualKeys.length && expectedKeys.every((k, i) => k === actualKeys[i]),
    'dist-build-info.txt keys do not match the required set exactly',
  )
  for (const k of [
    'package_name',
    'checkout_head',
    'short_sha',
    'event_sha',
    'pr_head',
    'ref',
    'event_name',
    'version',
    'dist_file_count',
    'license_sha256',
    'third_party_notices_sha256',
    'dist_manifest_sha256',
    'dist_zip_sha256',
    'distributable',
    'distribution_note',
  ]) {
    assert(typeof info.get(k) === 'string', `dist-build-info.txt missing ${k}`)
  }
  assert(info.get('package_name') === 'nodekeep', 'build-info package_name must be nodekeep')
  assert(info.get('version') === pkg.version, 'build-info version must equal package.json version')
  assert(
    info.get('checkout_head') === mainSha,
    'build-info checkout_head must equal locked main SHA',
  )
  assert(info.get('event_sha') === mainSha, 'build-info event_sha must equal locked main SHA')
  assert(
    /^[0-9a-f]{7,12}$/.test(info.get('short_sha')) && mainSha.startsWith(info.get('short_sha')),
    'build-info short_sha must be a prefix of locked main SHA',
  )
  assert(info.get('pr_head') === '', 'build-info pr_head must be empty')
  assert(info.get('ref') === mainRef, 'build-info ref must be refs/heads/main')
  assert(info.get('event_name') === 'push', 'build-info event_name must be push')
  assert(info.get('distributable') === 'true', 'build-info distributable must be true')
  assert(/^\d+$/.test(info.get('dist_file_count')), 'build-info dist_file_count must be an integer')
  assert(isHex64(info.get('license_sha256')), 'build-info license_sha256 invalid')
  assert(
    isHex64(info.get('third_party_notices_sha256')),
    'build-info third_party_notices_sha256 invalid',
  )
  assert(isHex64(info.get('dist_manifest_sha256')), 'build-info dist_manifest_sha256 invalid')
  assert(isHex64(info.get('dist_zip_sha256')), 'build-info dist_zip_sha256 invalid')
  assert(
    info.get('dist_zip_sha256') === actualZipSha,
    'build-info dist_zip_sha256 must equal actual dist.zip SHA-256',
  )
  assert(
    info.get('license_sha256') === sha256(licenseBuf),
    'build-info license_sha256 must equal tracked LICENSE SHA-256',
  )
  assert(
    info.get('third_party_notices_sha256') === sha256(noticesBuf),
    'build-info third_party_notices_sha256 must equal tracked notices SHA-256',
  )
  const note = info.get('distribution_note')
  assert(
    note.length > 0 && note.length <= 200 && !/[\u0000-\u001f\u007f-\u009f]/.test(note),
    'build-info distribution_note invalid',
  )
  const fileCount = Number(info.get('dist_file_count'))
  const distInfo = validateDistZip(distZip, {
    license: licenseBuf,
    notices: noticesBuf,
    expectedFileCount: fileCount,
    expectedManifestSha256: info.get('dist_manifest_sha256'),
  })
  return {
    files: outerFiles,
    distZip,
    shaFile,
    buildInfo,
    buildInfoMap: info,
    distInfo,
    distSha256: actualZipSha,
    shaFileSha256: sha256(shaFile),
    buildInfoSha256: sha256(buildInfo),
    shaFileBytes: shaFile.length,
    buildInfoBytes: buildInfo.length,
    distBytes: distZip.length,
  }
}

async function fetchAndValidateArtifact(
  api,
  { repo, mainSha, artifact, pkg, expected, licenseBuf, noticesBuf },
) {
  const outerBuf = await api.downloadArtifactZip(repo, artifact.id)
  const outerSha = sha256(outerBuf)
  assert(
    artifact.digest === `sha256:${outerSha}`,
    'downloaded artifact archive SHA-256 differs from locked artifact digest',
  )
  assert(
    outerBuf.length === artifact.size_in_bytes,
    'downloaded artifact archive size differs from locked size',
  )
  const outerFiles = validateOuterArtifactZip(outerBuf)
  const validated = validateArtifactFiles(outerFiles, {
    mainSha,
    mainRef: 'refs/heads/main',
    pkg,
    expected,
    licenseBuf,
    noticesBuf,
  })
  return { ...validated, outerSha, outerBytes: outerBuf.length }
}

function makeTitle(tag) {
  return `NodeKeep ${tag}`
}

function validateReleaseCore(rel, { tag, mainSha, mainRef, notesText, label }) {
  assert(rel && typeof rel === 'object', `${label}: release payload missing`)
  assert(isPositiveInt(rel.id), `${label}: release id missing/invalid`)
  assert(rel.tag_name === tag, `${label}: release tag_name mismatch`)
  assert(rel.name === makeTitle(tag), `${label}: release title mismatch`)
  assert(typeof rel.target_commitish === 'string', `${label}: target_commitish missing`)
  assert(
    rel.target_commitish === mainSha || (rel.target_commitish === 'main' && mainRef === mainSha),
    `${label}: target_commitish does not resolve to locked main SHA`,
  )
  assert(
    typeof rel.body === 'string' &&
      normalizeReleaseBody(rel.body) === normalizeReleaseBody(notesText),
    `${label}: release body differs from locked fixed release notes`,
  )
  assert(rel.assets !== undefined && Array.isArray(rel.assets), `${label}: release assets missing`)
}

function validateAssetEntry(asset, expectedByName, label) {
  assert(asset && typeof asset === 'object', `${label}: asset payload missing`)
  assert(isPositiveInt(asset.id), `${label}: asset id missing/invalid`)
  assert(
    typeof asset.name === 'string' && expectedByName.has(asset.name),
    `${label}: unexpected asset name ${asset.name}`,
  )
  const exp = expectedByName.get(asset.name)
  assert(asset.state === 'uploaded', `${label}: asset ${asset.name} state is not uploaded`)
  assert(asset.size === exp.size, `${label}: asset ${asset.name} size mismatch`)
  assert(asset.digest === `sha256:${exp.sha256}`, `${label}: asset ${asset.name} digest mismatch`)
}

function validateDraftAssets(rel, expectedAssets, label, { allowMissing }) {
  const expectedByName = new Map(expectedAssets.map((a) => [a.name, a]))
  const seen = new Set()
  const existing = new Map()
  for (const asset of rel.assets) {
    assert(!seen.has(asset?.name), `${label}: duplicate asset name ${asset?.name}`)
    seen.add(asset?.name)
    validateAssetEntry(asset, expectedByName, label)
    existing.set(asset.name, asset)
  }
  if (!allowMissing)
    assert(rel.assets.length === expectedAssets.length, `${label}: asset count mismatch`)
  return existing
}

async function inspectPublishState(api, { repo, tag, mainSha, expectedAssets, notesText }) {
  const mainNow = await api.getMainSha(repo)
  assert(mainNow === mainSha, 'main moved: current main SHA differs from locked main SHA')
  const tagRef = await api.getTagRef(repo, tag)
  if (tagRef) {
    assert(
      tagRef.object?.sha === mainSha,
      `existing tag ${tag} points to ${tagRef.object?.sha || 'unknown'}, not locked main SHA`,
    )
    assert(tagRef.object?.type === 'commit', `existing tag ${tag} is not a lightweight commit tag`)
  }
  const releases = await api.listReleases(repo)
  const matching = releases.filter((r) => r?.tag_name === tag)
  if (matching.length > 1)
    fail(`multiple releases/drafts exist for tag ${tag}; refusing to choose or overwrite`)
  if (matching.length === 0) return { tagRef, release: null, status: 'none' }
  const rel = matching[0]
  validateReleaseCore(rel, {
    tag,
    mainSha,
    mainRef: mainNow,
    notesText,
    label: 'existing release',
  })
  assert(tagRef, `release/draft ${rel.id} exists without a matching tag ref; refusing unsafe state`)
  if (rel.draft === true) {
    assert(rel.prerelease !== true, 'existing draft must not be prerelease')
    const assets = validateDraftAssets(rel, expectedAssets, 'existing draft', {
      allowMissing: true,
    })
    return { tagRef, release: rel, existingAssets: assets, status: 'draft' }
  }
  assert(rel.draft === false, 'release draft field invalid')
  assert(rel.prerelease === false, 'existing published release must not be prerelease')
  assert(
    typeof rel.published_at === 'string' && Number.isFinite(Date.parse(rel.published_at)),
    'existing published release missing published_at',
  )
  assert(
    typeof rel.html_url === 'string' && rel.html_url.startsWith('https://'),
    'existing published release missing html_url',
  )
  validateDraftAssets(rel, expectedAssets, 'existing published release', { allowMissing: false })
  return { tagRef, release: rel, status: 'published' }
}

function buildSummaryPreflight({ locked, notesText, verification, runUrl }) {
  const lines = [
    '# NodeKeep release preflight (read-only lock)',
    '',
    '> This preflight did **not** write to GitHub. Read-only checks passed and the object below is locked for the protected `release` environment approval.',
    '> External prerequisites are NOT verifiable by this workflow: repository renamed & approved, separate owner approval record, protected `release` environment with required reviewers + prevent self-review + no bypass, branch protection. If any prerequisite is unprotected or cannot be proven, do NOT approve; default deny.',
    '',
    '| Object | Locked value |',
    '|---|---|',
    `| Target repository | \`${locked.target_repository}\` |`,
    `| Main / target commit SHA | \`${locked.main_sha}\` |`,
    `| Release tag | \`${locked.tag}\` |`,
    `| Release title | \`${locked.release_title}\` |`,
    `| Package | \`${locked.package_name}\` v\`${locked.version}\` |`,
    `| Verify workflow path | \`${locked.verify_workflow_path}\` |`,
    `| Verify workflow id | \`${locked.verify_workflow_id}\` |`,
    `| Verify workflow blob / sha256 | \`${locked.verify_workflow_blob_sha}\` / \`${locked.verify_workflow_sha256}\` |`,
    `| Verify run id / attempt | \`${locked.verify_run_id}\` / \`${locked.verify_run_attempt}\` |`,
    `| Run URL | ${runUrl || '(not provided)'} |`,
    `| Artifact id | \`${locked.verify_artifact_id}\` |`,
    `| Artifact name | \`${locked.verify_artifact_name}\` |`,
    `| Artifact outer digest / size | \`${locked.verify_artifact_outer_digest}\` / ${locked.verify_artifact_size} bytes |`,
    `| Expected dist.zip SHA-256 | \`${locked.expected_dist_sha256}\` |`,
    `| Expected dist.zip.sha256 SHA-256 | \`${locked.expected_sha256_file_sha256}\` |`,
    `| Expected dist-build-info.txt SHA-256 | \`${locked.expected_build_info_sha256}\` |`,
    `| Fixed release notes file | \`${locked.notes_path}\` (blob \`${locked.notes_blob_sha}\`, sha256 \`${locked.notes_sha256}\`, ${Buffer.byteLength(notesText, 'utf8')} bytes) |`,
    `| Tracked LICENSE | \`${LICENSE_PATH}\` sha256 \`${locked.license_sha256}\` |`,
    `| Tracked third-party notices | \`${NOTICES_PATH}\` sha256 \`${locked.third_party_notices_sha256}\` |`,
    `| dist file count / manifest sha256 | ${locked.dist_file_count} / \`${locked.dist_manifest_sha256}\` |`,
    `| Owner approval record (external, asserted) | \`${locked.approval_record}\` |`,
    '',
    'Verification completed in preflight:',
    `- outer artifact archive exact 3 regular files, SHA-256 matches artifact API digest (${verification.outerBytes} bytes)`,
    '- strict archive validation before extraction: dist/ boundary, no duplicates/symlinks/traversal/extra entries',
    '- dist.zip.sha256 single exact line -> dist.zip; all three independent expected digests matched',
    '- build-info exact key set; package/version/commit/ref/event/distributable bound to locked object',
    '- LICENSE (full Zephyruso MIT) and THIRD_PARTY_NOTICES byte-compared with tracked blobs at locked main SHA',
    '- release notes fixed tracked regular file (mode 100644) with no control characters',
    '',
    'After protected-environment approval, the publish job re-verifies all of the above by artifact ID, re-checks main immediately before the first write, and fails closed on any drift/conflict.',
    '',
  ]
  return lines.join('\n')
}

function buildSummaryPublished({ locked, result }) {
  const rel = result.release
  const lines = [
    `# NodeKeep ${locked.tag} release published`,
    '',
    `- Repository: \`${locked.target_repository}\``,
    `- Commit / tag target: \`${locked.main_sha}\``,
    `- Release ID: \`${rel.id}\``,
    `- Release URL: ${rel.html_url}`,
    `- Tested workflow run: \`${locked.verify_run_id}\` attempt \`${locked.verify_run_attempt}\`, artifact ID \`${locked.verify_artifact_id}\` (no rebuild)`,
    `- Release notes: fixed tracked \`${locked.notes_path}\` (sha256 \`${locked.notes_sha256}\`)`,
    `- Owner approval record (external, asserted): \`${locked.approval_record}\``,
    '',
    '| Asset | ID | Bytes | SHA-256 |',
    '|---|---|---|---|',
    ...rel.assets
      .slice()
      .sort((a, b) => a.name.localeCompare(b.name))
      .map(
        (a) =>
          `| \`${a.name}\` | \`${a.id}\` | ${a.size} | \`${String(a.digest).replace(/^sha256:/, '')}\` |`,
      ),
    '',
    `- Latest stable release: \`${result.latest ? 'yes' : 'no'}\``,
    ...result.resumedNotes.map((n) => `- Resume: ${n}`),
    '',
  ]
  return lines.join('\n')
}

function validateLockedOutputsFromEnv(env, inputs, { repo, sha, pkg }) {
  const locked = {}
  for (const k of LOCKED_OUTPUT_KEYS) {
    const v = env[`LOCKED_${k.toUpperCase()}`]
    assert(
      typeof v === 'string' && v.length > 0,
      `missing locked preflight output LOCKED_${k.toUpperCase()}`,
    )
    assert(
      !/[\u0000-\u001f\u007f-\u009f\r\n]/.test(v),
      `locked output ${k} contains control characters`,
    )
    locked[k] = v
  }
  assert(
    locked.target_repository === TARGET_REPOSITORY && locked.target_repository === repo,
    'locked target_repository mismatch',
  )
  assert(
    locked.main_sha === sha && locked.main_sha === inputs.confirm_sha,
    'locked main_sha mismatch',
  )
  assert(locked.target_commitish === locked.main_sha, 'locked target_commitish mismatch')
  assert(
    locked.tag === inputs.confirm_tag && locked.tag === `v${pkg.version}`,
    'locked tag mismatch',
  )
  assert(
    locked.package_name === 'nodekeep' && locked.version === pkg.version,
    'locked package metadata mismatch',
  )
  assert(locked.release_title === makeTitle(locked.tag), 'locked release title mismatch')
  assert(isPositiveIntString(locked.verify_workflow_id), 'locked workflow id invalid')
  assert(locked.verify_workflow_path === WORKFLOW_PATH, 'locked workflow path mismatch')
  assert(isBlobSha(locked.verify_workflow_blob_sha), 'locked workflow blob sha invalid')
  assert(isHex64(locked.verify_workflow_sha256), 'locked workflow sha256 invalid')
  assert(
    locked.verify_run_id === inputs.verify_run_id &&
      locked.verify_run_attempt === inputs.verify_run_attempt,
    'locked run id/attempt mismatch',
  )
  assert(isPositiveIntString(locked.verify_artifact_id), 'locked artifact id invalid')
  assert(
    locked.verify_artifact_name === `${ARTIFACT_PREFIX}${sha}`,
    'locked artifact name mismatch',
  )
  assert(
    /^sha256:[0-9a-f]{64}$/.test(locked.verify_artifact_outer_digest),
    'locked artifact digest invalid',
  )
  assert(/^\d+$/.test(locked.verify_artifact_size), 'locked artifact size invalid')
  assert(
    locked.expected_dist_sha256 === inputs.expected_dist_sha256,
    'locked expected dist digest mismatch',
  )
  assert(
    locked.expected_sha256_file_sha256 === inputs.expected_sha256_file_sha256,
    'locked expected sha256-file digest mismatch',
  )
  assert(
    locked.expected_build_info_sha256 === inputs.expected_build_info_sha256,
    'locked expected build-info digest mismatch',
  )
  assert(locked.notes_path === NOTES_PATH, 'locked notes path mismatch')
  assert(isBlobSha(locked.notes_blob_sha), 'locked notes blob sha invalid')
  assert(isHex64(locked.notes_sha256), 'locked notes sha256 invalid')
  assert(isHex64(locked.license_sha256), 'locked license sha256 invalid')
  assert(isHex64(locked.third_party_notices_sha256), 'locked third-party notices sha256 invalid')
  assert(/^\d+$/.test(locked.dist_file_count), 'locked dist_file_count invalid')
  assert(isHex64(locked.dist_manifest_sha256), 'locked dist manifest sha invalid')
  assert(locked.approval_record === inputs.approval_record, 'locked approval_record mismatch')
  return locked
}

async function verifyRepoIdentity(api, { repo, mainSha, locked, repoRoot }) {
  const mainNow = await api.getMainSha(repo)
  assert(mainNow === mainSha, `main SHA is ${mainNow}, but locked/approved main SHA is ${mainSha}`)
  const content = await resolveLockedContent(api, { repo, mainSha, repoRoot })
  if (locked) {
    assert(
      content.notesEntry.sha === locked.notes_blob_sha,
      'locked notes blob sha differs from tracked file at main SHA',
    )
    assert(
      content.notesSha256 === locked.notes_sha256,
      'locked notes sha256 differs from tracked file at main SHA',
    )
    assert(
      content.licenseSha256 === locked.license_sha256,
      'locked LICENSE sha256 differs from tracked file at main SHA',
    )
    assert(
      content.noticesSha256 === locked.third_party_notices_sha256,
      'locked third-party notices sha256 differs from tracked file at main SHA',
    )
    assert(
      content.verifyWorkflowEntry.sha === locked.verify_workflow_blob_sha,
      'locked verify workflow blob differs from tracked file at main SHA',
    )
    assert(
      content.workflowSha256 === locked.verify_workflow_sha256,
      'locked verify workflow sha256 differs from tracked file at main SHA',
    )
  }
  return content
}

function writeOutputFile(path, locked) {
  if (!path) return
  const lines = []
  for (const [k, v] of Object.entries(locked)) {
    assert(!/[\r\n]/.test(String(v)), `output ${k} contains newline`)
    lines.push(`${k}=${v}`)
  }
  appendFileSync(path, lines.join('\n') + '\n', 'utf8')
}

export async function runPreflight({
  env = process.env,
  repoRoot = process.cwd(),
  io = console,
  apiBase,
  offlineTest = false,
  allowedUploadOrigin = null,
} = {}) {
  const inputs = validateInputStrings(env)
  const ctx = validateGitHubEnv(env, inputs)
  if (apiBase) ctx.apiBase = apiBase
  if (offlineTest) ctx.offlineTest = true
  const pkg = readLocalPackage(repoRoot)
  assert(inputs.confirm_tag === `v${pkg.version}`, `confirm_tag must equal v${pkg.version}`)
  const api = new GitHubApi({
    baseUrl: ctx.apiBase,
    token: ctx.token,
    io,
    offlineTest: ctx.offlineTest,
    allowedUploadOrigin,
  })

  // Read-only preflight: resolve everything from GitHub APIs + tracked blobs + artifact by ID.
  const content = await verifyRepoIdentity(api, {
    repo: ctx.repository,
    mainSha: ctx.sha,
    locked: null,
    repoRoot,
  })
  const tagRef = await api.getTagRef(ctx.repository, inputs.confirm_tag)
  assert(tagRef === null, `tag ${inputs.confirm_tag} already exists; refusing preflight`)
  const releases = await api.listReleases(ctx.repository)
  assert(
    !releases.some((r) => r?.tag_name === inputs.confirm_tag),
    `a release/draft for ${inputs.confirm_tag} already exists; refusing preflight`,
  )

  const runInfo = await resolveLockedVerifyRun(api, {
    repo: ctx.repository,
    mainSha: ctx.sha,
    runId: ctx.runId,
    attempt: ctx.runAttempt,
  })
  assert(
    runInfo.workflowId.toString() === String(Number(runInfo.workflowId)),
    'invalid workflow id',
  )

  const expected = {
    expected_dist_sha256: inputs.expected_dist_sha256,
    expected_sha256_file_sha256: inputs.expected_sha256_file_sha256,
    expected_build_info_sha256: inputs.expected_build_info_sha256,
  }
  const verified = await fetchAndValidateArtifact(api, {
    repo: ctx.repository,
    mainSha: ctx.sha,
    artifact: runInfo.artifact,
    pkg,
    expected,
    licenseBuf: content.licenseBuf,
    noticesBuf: content.noticesBuf,
  })
  // Verify the workflow identity blob at the released SHA matches the checked-out file and the run's workflow_id.
  const wfEntry = content.verifyWorkflowEntry
  assert(
    wfEntry.mode === '100644' && wfEntry.type === 'blob',
    'verify workflow must be tracked regular file',
  )
  const locked = {
    target_repository: ctx.repository,
    main_sha: ctx.sha,
    tag: inputs.confirm_tag,
    package_name: pkg.name,
    version: pkg.version,
    release_title: makeTitle(inputs.confirm_tag),
    verify_workflow_id: String(runInfo.workflowId),
    verify_workflow_path: WORKFLOW_PATH,
    verify_workflow_blob_sha: wfEntry.sha,
    verify_workflow_sha256: content.workflowSha256,
    verify_run_id: inputs.verify_run_id,
    verify_run_attempt: inputs.verify_run_attempt,
    verify_run_url:
      runInfo.runUrl || `${ctx.serverUrl}/${ctx.repository}/actions/runs/${inputs.verify_run_id}`,
    verify_artifact_id: String(runInfo.artifact.id),
    verify_artifact_name: runInfo.artifact.name,
    verify_artifact_outer_digest: runInfo.artifact.digest,
    verify_artifact_size: String(runInfo.artifact.size_in_bytes),
    expected_dist_sha256: inputs.expected_dist_sha256,
    expected_sha256_file_sha256: inputs.expected_sha256_file_sha256,
    expected_build_info_sha256: inputs.expected_build_info_sha256,
    notes_path: NOTES_PATH,
    notes_blob_sha: content.notesEntry.sha,
    notes_sha256: content.notesSha256,
    license_sha256: content.licenseSha256,
    third_party_notices_sha256: content.noticesSha256,
    dist_file_count: verified.buildInfoMap.get('dist_file_count'),
    dist_manifest_sha256: verified.buildInfoMap.get('dist_manifest_sha256'),
    approval_record: inputs.approval_record,
    target_commitish: ctx.sha,
  }
  for (const [k, v] of Object.entries(locked)) {
    assert(typeof v === 'string' && v.length > 0 && !/[\r\n]/.test(v), `locked field ${k} invalid`)
  }
  writeOutputFile(ctx.outputFile, locked)
  const summary = buildSummaryPreflight({
    locked,
    notesText: content.notesText,
    verification: { outerBytes: verified.outerBytes },
    runUrl: locked.verify_run_url,
  })
  if (ctx.summaryFile) appendFileSync(ctx.summaryFile, summary + '\n', 'utf8')
  io.log?.(
    `preflight passed: ${locked.target_repository} @ ${locked.main_sha}, tag ${locked.tag}, run ${locked.verify_run_id}/${locked.verify_run_attempt}, artifact ${locked.verify_artifact_id}, dist.zip ${locked.expected_dist_sha256}`,
  )
  return { locked, verified, content, inputs, ctx }
}

export async function runPublish({
  env = process.env,
  repoRoot = process.cwd(),
  io = console,
  apiBase,
  offlineTest = false,
  allowedUploadOrigin = null,
} = {}) {
  const inputs = validateInputStrings(env)
  const ctx = validateGitHubEnv(env, inputs)
  if (apiBase) ctx.apiBase = apiBase
  if (offlineTest) ctx.offlineTest = true
  const pkg = readLocalPackage(repoRoot)
  assert(inputs.confirm_tag === `v${pkg.version}`, `confirm_tag must equal v${pkg.version}`)
  const locked = validateLockedOutputsFromEnv(env, inputs, {
    repo: ctx.repository,
    sha: ctx.sha,
    pkg,
  })
  const api = new GitHubApi({
    baseUrl: ctx.apiBase,
    token: ctx.token,
    io,
    offlineTest: ctx.offlineTest,
    allowedUploadOrigin,
  })
  const resumedNotes = []

  // ---- Write-free re-verification phase (must all pass before any mutation) ----
  const content = await verifyRepoIdentity(api, {
    repo: ctx.repository,
    mainSha: ctx.sha,
    locked,
    repoRoot,
  })
  const runInfo = await resolveLockedVerifyRun(api, {
    repo: ctx.repository,
    mainSha: ctx.sha,
    runId: ctx.runId,
    attempt: ctx.runAttempt,
  })
  assert(
    String(runInfo.workflowId) === locked.verify_workflow_id,
    'rerun/drift: workflow identity id differs from locked value',
  )
  assert(
    runInfo.artifact.id === Number(locked.verify_artifact_id),
    'artifact ID differs from locked preflight ID',
  )
  assert(
    runInfo.artifact.name === locked.verify_artifact_name,
    'artifact name differs from locked preflight value',
  )
  assert(
    runInfo.artifact.digest === locked.verify_artifact_outer_digest,
    'artifact outer digest differs from locked preflight value',
  )
  assert(
    String(runInfo.artifact.size_in_bytes) === locked.verify_artifact_size,
    'artifact size differs from locked preflight value',
  )
  const expected = {
    expected_dist_sha256: locked.expected_dist_sha256,
    expected_sha256_file_sha256: locked.expected_sha256_file_sha256,
    expected_build_info_sha256: locked.expected_build_info_sha256,
  }
  let verified = await fetchAndValidateArtifact(api, {
    repo: ctx.repository,
    mainSha: ctx.sha,
    artifact: runInfo.artifact,
    pkg,
    expected,
    licenseBuf: content.licenseBuf,
    noticesBuf: content.noticesBuf,
  })
  assert(
    verified.buildInfoMap.get('dist_file_count') === locked.dist_file_count,
    'dist_file_count differs from locked preflight value',
  )
  assert(
    verified.buildInfoMap.get('dist_manifest_sha256') === locked.dist_manifest_sha256,
    'dist manifest hash differs from locked preflight value',
  )
  assert(
    verified.distSha256 === locked.expected_dist_sha256,
    'dist.zip SHA-256 differs from locked expected digest',
  )
  assert(
    verified.shaFileSha256 === locked.expected_sha256_file_sha256,
    'dist.zip.sha256 SHA-256 differs from locked expected digest',
  )
  assert(
    verified.buildInfoSha256 === locked.expected_build_info_sha256,
    'dist-build-info.txt SHA-256 differs from locked expected digest',
  )

  const expectedAssets = ARTIFACT_FILES.map((name) => {
    const buf = verified.files.get(name)
    return { name, bytes: buf, size: buf.length, sha256: sha256(buf) }
  })
  const notesText = content.notesText
  let state = await inspectPublishState(api, {
    repo: ctx.repository,
    tag: locked.tag,
    mainSha: locked.main_sha,
    expectedAssets,
    notesText,
  })

  if (state.status === 'published') {
    resumedNotes.push(
      `release ${state.release.id} already published with exact locked object; no writes performed`,
    )
    const latestRes = await api.getOptional404(`/repos/${ctx.repository}/releases/latest`)
    const latest = latestRes.status === 200 && latestRes.data?.id === state.release.id
    const summary = buildSummaryPublished({
      locked,
      result: { release: state.release, latest, resumedNotes },
    })
    if (ctx.summaryFile) appendFileSync(ctx.summaryFile, summary + '\n', 'utf8')
    io.log?.(
      `already published: release ${state.release.id} matches locked object; no writes performed`,
    )
    return {
      status: 'already-published',
      locked,
      release: state.release,
      latest,
      verified,
      resumedNotes,
    }
  }

  // ---- First-write gate: re-check main, tag/release state, notes & artifact immediately before writes ----
  const mainBeforeWrite = await api.getMainSha(ctx.repository)
  assert(
    mainBeforeWrite === locked.main_sha,
    'main moved before first write; aborting without writes',
  )
  state = await inspectPublishState(api, {
    repo: ctx.repository,
    tag: locked.tag,
    mainSha: locked.main_sha,
    expectedAssets,
    notesText,
  })
  if (state.status === 'published') {
    // Raced to published with exact match between checks: no writes needed.
    resumedNotes.push(
      'release became published with exact match before first write; no writes performed',
    )
    const latestRes = await api.getOptional404(`/repos/${ctx.repository}/releases/latest`)
    const latest = latestRes.status === 200 && latestRes.data?.id === state.release.id
    return {
      status: 'already-published',
      locked,
      release: state.release,
      latest,
      verified,
      resumedNotes,
    }
  }
  assert(
    state.status === 'none' || state.status === 'draft',
    'unexpected release state before write',
  )

  // 1) Tag: create only if absent; existing tag was verified to point at locked main SHA.
  if (!state.tagRef) {
    const body = { ref: `refs/tags/${locked.tag}`, sha: locked.main_sha }
    const created = await api.post(`/repos/${ctx.repository}/git/refs`, body, { expected: [201] })
    assert(
      created.data?.ref === `refs/tags/${locked.tag}`,
      'created tag response has unexpected ref',
    )
    assert(created.data?.object?.sha === locked.main_sha, 'created tag response has unexpected SHA')
    const check = await api.getTagRef(ctx.repository, locked.tag)
    assert(
      check && check.object?.sha === locked.main_sha && check.object?.type === 'commit',
      'tag creation verification failed',
    )
    resumedNotes.push(`created tag ${locked.tag} at ${locked.main_sha}`)
  } else {
    resumedNotes.push(`resumed existing tag ${locked.tag} pointing at locked main SHA`)
  }

  // 2) Draft release: create if absent, taking the unique ID directly from this POST response.
  let rel = state.release
  if (!rel) {
    const payload = {
      tag_name: locked.tag,
      target_commitish: locked.main_sha,
      name: locked.release_title,
      body: notesText,
      draft: true,
      prerelease: false,
    }
    const created = await api.post(`/repos/${ctx.repository}/releases`, payload, {
      expected: [201],
    })
    const id = created.data?.id
    assert(isPositiveInt(id), 'draft release creation response missing a valid unique integer id')
    validateReleaseCore(created.data, {
      tag: locked.tag,
      mainSha: locked.main_sha,
      mainRef: locked.main_sha,
      notesText,
      label: 'created draft',
    })
    assert(
      created.data.draft === true && created.data.prerelease === false,
      'created release is not a non-prerelease draft',
    )
    api.validateReleaseUploadUrl(created.data, ctx.repository, id)
    const byId = await api.getReleaseById(ctx.repository, id)
    assert(
      byId.draft === true && byId.prerelease === false,
      'draft release by ID is not an unpublished non-prerelease draft',
    )
    validateReleaseCore(byId, {
      tag: locked.tag,
      mainSha: locked.main_sha,
      mainRef: locked.main_sha,
      notesText,
      label: 'draft by id',
    })
    api.validateReleaseUploadUrl(byId, ctx.repository, id)
    assert(
      Array.isArray(byId.assets) && byId.assets.length === 0,
      'new draft release unexpectedly already has assets',
    )
    const all = await api.listReleases(ctx.repository)
    const matching = all.filter((r) => r?.tag_name === locked.tag)
    assert(
      matching.length === 1 && matching[0]?.id === id,
      'draft release tag is not unique after creation',
    )
    rel = byId
    resumedNotes.push(`created draft release id ${id} (unique ID from creation response)`)
  } else {
    assert(rel.draft === true && rel.prerelease === false, 'resumed release is not a draft')
    resumedNotes.push(`resumed draft release id ${rel.id}`)
  }
  const relId = rel.id
  assert(isPositiveInt(relId), 'release id missing')

  // 3) Upload only missing expected assets by release ID; existing matching assets are never duplicated.
  let existing = validateDraftAssets(rel, expectedAssets, 'draft before upload', {
    allowMissing: true,
  })
  for (const asset of expectedAssets) {
    if (existing.has(asset.name)) continue
    // Refuse if state changed unexpectedly just before upload.
    const fresh = await api.getReleaseById(ctx.repository, relId)
    const freshExisting = validateDraftAssets(fresh, expectedAssets, 'draft before upload', {
      allowMissing: true,
    })
    if (freshExisting.has(asset.name)) {
      existing = freshExisting
      continue
    }
    // Use only this draft's upload_url template on the upload host, never the API base.
    const uploadTemplate = api.validateReleaseUploadUrl(fresh, ctx.repository, relId)
    const a = await api.uploadReleaseAsset({
      repo: ctx.repository,
      releaseId: relId,
      uploadTemplate,
      asset,
    })
    assert(isPositiveInt(a?.id), `uploaded asset ${asset.name} response missing id`)
    assert(a.name === asset.name, `uploaded asset name mismatch for ${asset.name}`)
    assert(a.state === 'uploaded', `uploaded asset ${asset.name} state is not uploaded`)
    assert(a.size === asset.size, `uploaded asset ${asset.name} size mismatch`)
    assert(a.digest === `sha256:${asset.sha256}`, `uploaded asset ${asset.name} digest mismatch`)
    resumedNotes.push(`uploaded ${asset.name} (asset id ${a.id})`)
    existing.set(asset.name, a)
  }

  // Re-read the draft by ID and verify tag target, draft state, notes/title, and exact three assets.
  const tagRefAfterAssets = await api.getTagRef(ctx.repository, locked.tag)
  assert(
    tagRefAfterAssets &&
      tagRefAfterAssets.object?.sha === locked.main_sha &&
      tagRefAfterAssets.object?.type === 'commit',
    'tag target changed during asset upload',
  )
  rel = await api.getReleaseById(ctx.repository, relId)
  validateReleaseCore(rel, {
    tag: locked.tag,
    mainSha: locked.main_sha,
    mainRef: locked.main_sha,
    notesText,
    label: 'draft after uploads',
  })
  assert(rel.draft === true && rel.prerelease === false, 'draft state changed during asset upload')
  const assetsBeforePublish = validateDraftAssets(rel, expectedAssets, 'draft after uploads', {
    allowMissing: false,
  })
  assert(rel.assets.length === 3, 'draft must have exactly three assets before publishing')
  for (const [name, a] of assetsBeforePublish) {
    const known = existing.get(name)
    assert(
      known && known.id === a.id,
      `asset id changed between upload and post-upload read for ${name}`,
    )
  }

  // 4) Publish by release ID (never by tag), after the final complete re-read of main, tag and draft object.
  // This reduces drift risk; it cannot eliminate platform-side races, so post-publish verification remains.
  const mainBeforePublish = await api.getMainSha(ctx.repository)
  assert(
    mainBeforePublish === locked.main_sha,
    'main moved before publish; leaving draft unpublished',
  )
  const tagBeforePublish = await api.getTagRef(ctx.repository, locked.tag)
  assert(
    tagBeforePublish &&
      tagBeforePublish.object?.sha === locked.main_sha &&
      tagBeforePublish.object?.type === 'commit',
    'tag target changed before publish; leaving draft unpublished',
  )
  const current = await api.getReleaseById(ctx.repository, relId)
  assert(current.id === relId, 'release id changed before publish')
  validateReleaseCore(current, {
    tag: locked.tag,
    mainSha: locked.main_sha,
    mainRef: mainBeforePublish,
    notesText,
    label: 'pre-publish final re-read',
  })
  assert(
    current.draft === true && current.prerelease === false,
    'release is no longer a draft before publish',
  )
  const currentAssets = validateDraftAssets(current, expectedAssets, 'pre-publish final re-read', {
    allowMissing: false,
  })
  assert(current.assets.length === 3, 'pre-publish final re-read asset count mismatch')
  for (const [name, a] of assetsBeforePublish) {
    const nowAsset = currentAssets.get(name)
    assert(nowAsset.id === a.id, `pre-publish asset id changed for ${name}`)
    assert(
      nowAsset.name === a.name &&
        nowAsset.size === a.size &&
        nowAsset.digest === a.digest &&
        nowAsset.state === a.state,
      `pre-publish asset fields changed for ${name}`,
    )
  }
  const publishRes = await api.patch(`/repos/${ctx.repository}/releases/${relId}`, {
    draft: false,
    prerelease: false,
    make_latest: true,
  })
  assert(publishRes.data?.id === relId, 'publish response id mismatch')
  assert(
    publishRes.data?.draft === false && publishRes.data?.prerelease === false,
    'publish response not published non-prerelease',
  )
  assert(
    typeof publishRes.data?.published_at === 'string' &&
      Number.isFinite(Date.parse(publishRes.data.published_at)),
    'publish response missing published_at',
  )

  // Final verification by ID, tag ref, assets, latest.
  const finalRel = await api.getReleaseById(ctx.repository, relId)
  validateReleaseCore(finalRel, {
    tag: locked.tag,
    mainSha: locked.main_sha,
    mainRef: locked.main_sha,
    notesText,
    label: 'published release',
  })
  assert(
    finalRel.draft === false && finalRel.prerelease === false && finalRel.published_at,
    'published release state invalid',
  )
  assert(finalRel.html_url?.startsWith('https://'), 'published release html_url missing')
  const finalAssets = validateDraftAssets(finalRel, expectedAssets, 'published release', {
    allowMissing: false,
  })
  assert(finalRel.assets.length === 3, 'published release asset count mismatch')
  for (const [name, a] of assetsBeforePublish) {
    assert(finalAssets.get(name).id === a.id, `published asset id changed for ${name}`)
  }
  const tagRefFinal = await api.getTagRef(ctx.repository, locked.tag)
  assert(
    tagRefFinal &&
      tagRefFinal.object?.sha === locked.main_sha &&
      tagRefFinal.object?.type === 'commit',
    'final tag target mismatch',
  )
  const latestRes = await api.get(`/repos/${ctx.repository}/releases/latest`)
  assert(
    latestRes.data?.id === relId && latestRes.data?.tag_name === locked.tag,
    'published release is not latest',
  )

  const summary = buildSummaryPublished({
    locked,
    result: { release: finalRel, latest: true, resumedNotes },
  })
  if (ctx.summaryFile) appendFileSync(ctx.summaryFile, summary + '\n', 'utf8')
  io.log?.(
    `published NodeKeep ${locked.tag}: release id ${relId}, assets ${finalRel.assets.map((a) => `${a.name}:${a.id}`).join(', ')}`,
  )
  return { status: 'published', locked, release: finalRel, latest: true, verified, resumedNotes }
}

function parseCli(argv) {
  const [command, ...rest] = argv
  if (!['preflight', 'publish'].includes(command)) {
    fail('usage: nk-release.mjs preflight|publish [--offline-api-base <url>] [--offline-selftest]')
  }
  const opts = {}
  for (let i = 0; i < rest.length; i++) {
    const a = rest[i]
    if (a === '--offline-api-base') {
      const v = rest[++i]
      if (!v) fail('missing value for --offline-api-base')
      opts.offlineApiBase = v
    } else if (a === '--offline-selftest') {
      opts.offlineSelftest = true
    } else {
      fail(`unexpected argument: ${a}`)
    }
  }
  return { command, opts }
}

export async function runCli(argv, env = process.env, io = console) {
  const { command, opts } = parseCli(argv)
  const offline = !!opts.offlineApiBase
  if (offline && env.NK_OFFLINE_SELFTEST !== '1') {
    fail('offline API base is only allowed when NK_OFFLINE_SELFTEST=1')
  }
  if (offline && !opts.offlineSelftest)
    fail('--offline-selftest is required with --offline-api-base')
  const fn = command === 'preflight' ? runPreflight : runPublish
  return fn({
    env,
    repoRoot: process.cwd(),
    io,
    apiBase: opts.offlineApiBase,
    offlineTest: offline,
  })
}

async function main() {
  try {
    await runCli(process.argv.slice(2), process.env, console)
  } catch (error) {
    const msg = error instanceof Error ? error.message : String(error)
    process.stderr.write(`nk-release: ${msg}\n`)
    process.exitCode = 1
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  await main()
}
