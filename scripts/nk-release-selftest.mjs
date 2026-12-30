#!/usr/bin/env node
// Offline simulation + adversarial checks for the NodeKeep archive validators and
// release workflow scripts. No external network: a local mock GitHub API server is
// used; no real tag/release is ever created. Run: node scripts/nk-release-selftest.mjs
import assert from 'node:assert/strict'
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs'
import http from 'node:http'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { deflateRawSync } from 'node:zlib'
import {
  computeDistManifest,
  crc32,
  gitBlobSha1,
  runArchiveCli,
  sha256,
  validateDistZip,
  validateOuterArtifactZip,
  validateReleaseNotes,
  validateSha256File,
} from './nk-archive-verify.mjs'
import {
  ARTIFACT_FILES,
  expandAssetUploadUrl,
  INPUT_ENV_KEYS,
  LOCKED_OUTPUT_KEYS,
  lockDigest,
  runCli,
  runPreflight,
  runPublish,
  TARGET_REPOSITORY,
  validateUploadUrlTemplate,
} from './nk-release.mjs'

const REPO_ROOT = resolve(fileURLToPath(new URL('..', import.meta.url)))
const TEST_TOKEN = 'selftest-token-do-not-log-9f3a'
const SIGNED_QUERY_SECRET = 'SECRET_SIG_7d1c'
const MAIN_SHA = '0123456789abcdef0123456789abcdef01234567'
const SHORT_SHA = MAIN_SHA.slice(0, 7)
const OTHER_SHA = 'fedcba9876543210fedcba9876543210fedcba98'
const WORKFLOW_ID = 55501
const RUN_ID = 424242
const RUN_ATTEMPT = 1
const ARTIFACT_ID = 777001
const APPROVAL_RECORD = 'owner-approval-selftest-001'

let pass = 0
const failures = []
const check = (name) => {
  pass++
  console.log(`ok - ${name}`)
}
const expectRejects = async (name, fn, pattern) => {
  let threw = false
  try {
    await fn()
  } catch (e) {
    threw = true
    const msg = e instanceof Error ? e.message : String(e)
    if (pattern && !pattern.test(msg)) {
      throw new Error(
        `${name}: rejected but message ${JSON.stringify(msg)} does not match ${pattern}`,
      )
    }
  }
  if (!threw) throw new Error(`${name}: expected rejection but call succeeded`)
  check(name)
}

// ---------- minimal zip writer for fixtures (central directory + deflate/store) ----------
function makeZip(entries) {
  const localParts = []
  const centralParts = []
  let offset = 0
  for (const e of entries) {
    const name = Buffer.from(e.name, 'utf8')
    const data = e.isDir ? Buffer.alloc(0) : Buffer.from(e.data ?? '')
    const method = e.isDir ? 0 : (e.method ?? 8)
    const compressed = method === 8 ? deflateRawSync(data) : data
    const crc = e.crcOverride !== undefined ? e.crcOverride : crc32(data)
    const usize = e.usizeOverride !== undefined ? e.usizeOverride : data.length
    const csize = e.csizeOverride !== undefined ? e.csizeOverride : compressed.length
    const flags = 0x0800 | (e.flags ?? 0)
    const mode = e.mode ?? (e.isDir ? 0o040755 : 0o100644)
    const local = Buffer.alloc(30)
    local.writeUInt32LE(0x04034b50, 0)
    local.writeUInt16LE(20, 4)
    local.writeUInt16LE(flags, 6)
    local.writeUInt16LE(method, 8)
    local.writeUInt16LE(0, 10)
    local.writeUInt16LE(0, 12)
    local.writeUInt32LE(crc >>> 0, 14)
    local.writeUInt32LE(csize >>> 0, 18)
    local.writeUInt32LE(usize >>> 0, 22)
    local.writeUInt16LE(name.length, 26)
    local.writeUInt16LE(0, 28)
    localParts.push(local, name, e.isDir ? Buffer.alloc(0) : compressed)
    const central = Buffer.alloc(46)
    central.writeUInt32LE(0x02014b50, 0)
    central.writeUInt16LE(0x031e, 4)
    central.writeUInt16LE(20, 6)
    central.writeUInt16LE(flags, 8)
    central.writeUInt16LE(method, 10)
    central.writeUInt16LE(0, 12)
    central.writeUInt16LE(0, 14)
    central.writeUInt32LE(crc >>> 0, 16)
    central.writeUInt32LE(csize >>> 0, 20)
    central.writeUInt32LE(usize >>> 0, 24)
    central.writeUInt16LE(name.length, 28)
    central.writeUInt16LE(0, 30)
    central.writeUInt16LE(0, 32)
    central.writeUInt16LE(0, 34)
    central.writeUInt16LE(0, 36)
    central.writeUInt32LE((mode << 16) >>> 0, 38)
    central.writeUInt32LE(offset, 42)
    centralParts.push(central, name)
    offset += 30 + name.length + (e.isDir ? 0 : compressed.length)
  }
  const centralBuf = Buffer.concat(centralParts)
  const eocd = Buffer.alloc(22)
  eocd.writeUInt32LE(0x06054b50, 0)
  eocd.writeUInt16LE(0, 4)
  eocd.writeUInt16LE(0, 6)
  eocd.writeUInt16LE(entries.length, 8)
  eocd.writeUInt16LE(entries.length, 10)
  eocd.writeUInt32LE(centralBuf.length, 12)
  eocd.writeUInt32LE(offset, 16)
  eocd.writeUInt16LE(0, 20)
  return Buffer.concat([...localParts, centralBuf, eocd])
}

// ---------- archive validator tests ----------
async function runArchiveTests() {
  const licenseBuf = readFileSync(join(REPO_ROOT, 'LICENSE'))
  const noticesBuf = readFileSync(join(REPO_ROOT, 'public/THIRD_PARTY_NOTICES.md'))
  const notesBuf = readFileSync(join(REPO_ROOT, 'docs/release-notes.md'))
  const tmp = mkdtempSync(join(tmpdir(), 'nk-selftest-archive-'))
  try {
    const distDir = join(tmp, 'dist')
    mkdirSync(join(distDir, 'assets'), { recursive: true })
    const distFiles = {
      'index.html': Buffer.from('<!doctype html><title>NodeKeep</title>'),
      'assets/index-test.js': Buffer.from(
        'const v="3.32.0";const c="0123456";const brand="NodeKeep";',
      ),
      LICENSE: licenseBuf,
      'THIRD_PARTY_NOTICES.md': noticesBuf,
    }
    for (const [rel, buf] of Object.entries(distFiles)) writeFileSync(join(distDir, rel), buf)
    const manifest = computeDistManifest(new Map(Object.entries(distFiles)))
    const zipEntries = [
      { name: 'dist/', isDir: true },
      { name: 'dist/assets/', isDir: true },
      ...Object.entries(distFiles).map(([rel, data]) => ({
        name: `dist/${rel}`,
        data,
        method: rel.endsWith('.html') ? 0 : 8,
      })),
    ]
    const zip = makeZip(zipEntries)
    const zipSha = sha256(zip)
    const shaText = `${zipSha}  dist.zip\n`

    validateReleaseNotes(notesBuf)
    check('valid fixed release notes pass validator')
    assert.equal(validateSha256File(Buffer.from(shaText), 'dist.zip'), zipSha)
    check('valid single-exact sha256 file passes')
    const info = validateDistZip(zip, {
      expectedDir: distDir,
      license: licenseBuf,
      notices: noticesBuf,
      expectedFileCount: manifest.count,
      expectedManifestSha256: manifest.sha256,
    })
    assert.equal(info.fileCount, 4)
    assert.equal(info.manifestSha256, manifest.sha256)
    check('valid dist.zip passes strict boundary/duplicate/symlink/extra + license/notices checks')

    const outer = makeZip([
      { name: 'dist.zip', data: zip },
      { name: 'dist.zip.sha256', data: Buffer.from(shaText) },
      { name: 'dist-build-info.txt', data: Buffer.from('a=b\n') },
    ])
    const outerFiles = validateOuterArtifactZip(outer)
    assert.equal(outerFiles.size, 3)
    check('valid outer artifact zip with exact 3 regular files passes')

    const mod = (idx, data) => zipEntries.map((e, i) => (i === idx ? { ...e, data } : e))
    // sha file rejection cases
    for (const [name, text] of [
      ['two lines', `${zipSha}  dist.zip\n${zipSha}  other.zip\n`],
      ['wrong filename', `${zipSha}  other.zip\n`],
      ['binary marker', `${zipSha} *dist.zip\n`],
      ['uppercase hex', `${zipSha.toUpperCase()}  dist.zip\n`],
      ['CRLF', `${zipSha}  dist.zip\r\n`],
      ['extra spaces', `${zipSha}   dist.zip\n`],
      ['empty', ''],
    ]) {
      await expectRejects(`sha256 file rejected: ${name}`, () =>
        validateSha256File(Buffer.from(text), 'dist.zip'),
      )
    }

    // dist.zip adversarial cases
    const baseEntries = () => zipEntries.map((e) => ({ ...e }))
    const distZipReject = async (name, entries, opts = {}) => {
      await expectRejects(`dist.zip rejected: ${name}`, () =>
        validateDistZip(makeZip(entries), { license: licenseBuf, notices: noticesBuf, ...opts }),
      )
    }
    await distZipReject('path traversal', [...baseEntries(), { name: 'dist/../evil', data: 'x' }])
    await distZipReject('absolute path', [...baseEntries(), { name: '/dist/evil', data: 'x' }])
    await distZipReject('backslash path', [...baseEntries(), { name: 'dist\\evil', data: 'x' }])
    await distZipReject('outside dist boundary extra file', [
      ...baseEntries(),
      { name: 'README.md', data: 'x' },
    ])
    await distZipReject(
      'extra file under dist not in expected dir',
      [...baseEntries(), { name: 'dist/extra.txt', data: 'x' }],
      { expectedDir: distDir },
    )
    await distZipReject('duplicate entry', [
      ...baseEntries(),
      { name: 'dist/index.html', data: 'x' },
    ])
    await distZipReject('case-insensitive duplicate', [
      ...baseEntries(),
      { name: 'dist/INDEX.HTML', data: 'x' },
    ])
    await distZipReject('symlink entry', [
      ...baseEntries(),
      { name: 'dist/link', data: 'target', mode: 0o120777 },
    ])
    await distZipReject('special fifo entry', [
      ...baseEntries(),
      { name: 'dist/fifo', data: 'x', mode: 0o010644 },
    ])
    await distZipReject(
      'missing LICENSE',
      baseEntries().filter((e) => e.name !== 'dist/LICENSE'),
    )
    await distZipReject(
      'missing THIRD_PARTY_NOTICES',
      baseEntries().filter((e) => e.name !== 'dist/THIRD_PARTY_NOTICES.md'),
    )
    await distZipReject(
      'license not byte-identical',
      mod(
        baseEntries().findIndex((e) => e.name === 'dist/LICENSE'),
        Buffer.from('tampered'),
      ),
    )
    await distZipReject(
      'notices not byte-identical',
      mod(
        baseEntries().findIndex((e) => e.name === 'dist/THIRD_PARTY_NOTICES.md'),
        Buffer.from('tampered'),
      ),
    )
    await distZipReject('extra empty directory', [
      ...baseEntries(),
      { name: 'dist/empty/', isDir: true },
    ])
    await distZipReject('directory outside dist', [
      ...baseEntries(),
      { name: 'other/', isDir: true },
    ])
    await distZipReject('unsupported compression method', [
      ...baseEntries(),
      { name: 'dist/method12', data: 'x', method: 12 },
    ])
    await distZipReject('encrypted entry flag', [
      ...baseEntries(),
      { name: 'dist/enc', data: 'x', flags: 1 },
    ])
    await distZipReject('bad CRC', [
      ...baseEntries(),
      { name: 'dist/badcrc', data: 'payload', crcOverride: 1 },
    ])
    await distZipReject('size mismatch', [
      ...baseEntries(),
      { name: 'dist/badsize', data: 'payload', usizeOverride: 99 },
    ])
    await distZipReject('control char in entry name', [
      ...baseEntries(),
      { name: 'dist/bad\nname', data: 'x' },
    ])
    await distZipReject('file/dir path conflict', [
      ...baseEntries(),
      { name: 'dist/index.html/child', data: 'x' },
    ])
    await distZipReject('nested file count mismatch', baseEntries(), { expectedFileCount: 99 })
    await distZipReject('manifest mismatch', baseEntries(), {
      expectedManifestSha256: '0'.repeat(64),
    })
    await distZipReject('empty zip', [])
    // corrupt raw zip bytes (tamper compressed payload)
    const tampered = Buffer.from(zip)
    tampered[tampered.length - 1] ^= 0xff
    await expectRejects(
      'dist.zip rejected: corrupted archive bytes',
      () => validateDistZip(tampered, { license: licenseBuf, notices: noticesBuf }),
      /CRC|deflate|size|EOCD|central|signature/i,
    )

    // outer artifact zip adversarial cases
    const outerBase = [
      { name: 'dist.zip', data: zip },
      { name: 'dist.zip.sha256', data: Buffer.from(shaText) },
      { name: 'dist-build-info.txt', data: Buffer.from('a=b\n') },
    ]
    const outerReject = async (name, entries) => {
      await expectRejects(`outer artifact zip rejected: ${name}`, () =>
        validateOuterArtifactZip(makeZip(entries)),
      )
    }
    await outerReject('extra entry', [...outerBase, { name: 'extra.txt', data: 'x' }])
    await outerReject('missing entry', outerBase.slice(0, 2))
    await outerReject(
      'wrong filename',
      outerBase.map((e, i) => (i === 1 ? { ...e, name: 'sha256.txt' } : e)),
    )
    await outerReject('directory entry', [...outerBase, { name: 'dir/', isDir: true }])
    await outerReject('symlink entry', [...outerBase, { name: 'link', data: 'x', mode: 0o120777 }])
    await outerReject('duplicate entry', [...outerBase, { name: 'dist.zip', data: zip }])
    await outerReject('traversal entry', [...outerBase, { name: '../evil', data: 'x' }])

    // CLI argument / normal / rejection paths (pure function, no child process)
    const cliStdout = {
      write: (s) => {
        cliOut += s
      },
    }
    let cliOut = ''
    const runCliCapture = (args) => {
      cliOut = ''
      let err = ''
      const code = runArchiveCli(args, {
        stdout: cliStdout,
        stderr: {
          write: (s) => {
            err += s
          },
        },
      })
      return { code, out: cliOut, err }
    }
    const zipPath = join(tmp, 'dist.zip')
    const shaPath = join(tmp, 'dist.zip.sha256')
    const licPath = join(tmp, 'LICENSE')
    const notPath = join(tmp, 'THIRD_PARTY_NOTICES.md')
    writeFileSync(zipPath, zip)
    writeFileSync(shaPath, shaText)
    writeFileSync(licPath, licenseBuf)
    writeFileSync(notPath, noticesBuf)
    let r = runCliCapture([
      'verify-dist',
      '--zip',
      zipPath,
      '--sha256-file',
      shaPath,
      '--expected-dir',
      distDir,
      '--license',
      licPath,
      '--notices',
      notPath,
      '--print-manifest-sha',
    ])
    assert.equal(r.code, 0, r.err)
    assert.equal(r.out.trim(), manifest.sha256)
    check('archive CLI normal verify-dist + --print-manifest-sha returns exact manifest hash')
    r = runCliCapture([
      'verify-dist',
      '--zip',
      zipPath,
      '--sha256-file',
      shaPath,
      '--expected-dir',
      distDir,
      '--license',
      licPath,
      '--notices',
      notPath,
    ])
    assert.equal(r.code, 0, r.err)
    const summaryJson = JSON.parse(r.out)
    assert.equal(summaryJson.fileCount, 4)
    assert.equal(summaryJson.zipSha256, zipSha)
    check('archive CLI normal verify-dist JSON summary parameters/output valid')
    writeFileSync(join(tmp, 'bad.sha256'), `${'0'.repeat(64)}  dist.zip\n`)
    r = runCliCapture([
      'verify-dist',
      '--zip',
      zipPath,
      '--sha256-file',
      join(tmp, 'bad.sha256'),
      '--expected-dir',
      distDir,
      '--license',
      licPath,
      '--notices',
      notPath,
    ])
    assert.equal(r.code, 1)
    assert.match(r.err, /differs from sha256 file/)
    check('archive CLI rejects sha256 mismatch')
    for (const [name, args] of [
      ['missing required option', ['verify-dist', '--zip', zipPath]],
      ['unknown command', ['frobnicate']],
      [
        'unexpected argument',
        [
          'verify-dist',
          '--zip',
          zipPath,
          '--sha256-file',
          shaPath,
          '--license',
          licPath,
          '--notices',
          notPath,
          '--notes-file',
          'README.md',
        ],
      ],
      [
        'duplicate option',
        [
          'verify-dist',
          '--zip',
          zipPath,
          '--zip',
          zipPath,
          '--sha256-file',
          shaPath,
          '--license',
          licPath,
          '--notices',
          notPath,
        ],
      ],
      ['missing option value', ['verify-dist', '--zip']],
    ]) {
      r = runCliCapture(args)
      assert.equal(r.code, 1, name)
      assert.match(r.err, /nk-archive-verify:/, name)
    }
    check('archive CLI rejects malformed arguments (missing/unknown/duplicate/extra)')

    // release notes rejection cases
    for (const [name, buf] of [
      ['empty', Buffer.alloc(0)],
      ['blank', Buffer.from(' \n\n')],
      ['NUL control', Buffer.from('hello\x00world')],
      ['CR control', Buffer.from('hello\r\nworld')],
      ['tab control', Buffer.from('hello\tworld')],
      ['C1 control', Buffer.from('hello\u0085world', 'utf8')],
      ['bidi control', Buffer.from('hello\u202eworld', 'utf8')],
      ['invalid UTF-8', Buffer.from([0xff, 0xfe, 0x00])],
      ['oversized', Buffer.alloc(70 * 1024, 0x61)],
    ]) {
      await expectRejects(`release notes rejected: ${name}`, () => validateReleaseNotes(buf))
    }
  } finally {
    rmSync(tmp, { recursive: true, force: true })
  }
}

// ---------- mock GitHub API fixture ----------
function makeFixture(repoRoot, editDist) {
  const pkg = {
    name: 'nodekeep',
    version: readFileSync(join(repoRoot, 'app-rust/b/version'), 'utf8'),
  }
  const licenseBuf = readFileSync(join(repoRoot, 'LICENSE'))
  const noticesBuf = readFileSync(join(repoRoot, 'THIRD_PARTY_NOTICES.md'))
  const notesBuf = readFileSync(join(repoRoot, 'docs/release-notes.md'))
  const workflowBuf = readFileSync(join(repoRoot, '.github/workflows/dashboard-local.yml'))
  const blobs = new Map()
  const tree = []
  const addTracked = (p, buf, mode = '100644') => {
    const sha = gitBlobSha1(buf)
    blobs.set(sha, buf)
    tree.push({ path: p, mode, type: 'blob', sha })
  }
  addTracked('docs/release-notes.md', notesBuf)
  for (const f of ['app-rust/b/version', 'app-rust/b/repository'])
    addTracked(f, readFileSync(join(repoRoot, f)))
  addTracked('README.md', readFileSync(join(repoRoot, 'README.md')))
  addTracked('LICENSE', licenseBuf)
  addTracked('THIRD_PARTY_NOTICES.md', noticesBuf)
  addTracked('.github/workflows/dashboard-local.yml', workflowBuf)

  const distFiles = new Map([
    ['index.html', Buffer.from('<html data-release="01234567890123456789">')],
    ['sw.js', Buffer.from('worker')],
    ['nodekeep-beta-sw.js', Buffer.from('worker')],
    ['assets/01234567890123456789/dashboard_bg.wasm', Buffer.from('wasm')],
    ['assets/01234567890123456789/dashboard.js', Buffer.from('js')],
    [
      'assets/01234567890123456789/boot.js',
      Buffer.from(
        `const version="${pkg.version}";const commit="${SHORT_SHA}";const name="NodeKeep";`,
      ),
    ],
    ['LICENSE', licenseBuf],
    ['THIRD_PARTY_NOTICES.md', noticesBuf],
  ])
  // Rebuild all hashes so the rejection must come from the layout check.
  editDist?.(distFiles)
  const manifest = computeDistManifest(distFiles)
  const innerZip = makeZip([
    { name: 'dist/', isDir: true },
    { name: 'dist/assets/', isDir: true },
    ...[...distFiles.entries()].map(([rel, data]) => ({
      name: `dist/${rel}`,
      data,
      method: rel.endsWith('.html') ? 0 : 8,
    })),
  ])
  const distSha = sha256(innerZip)
  const shaFileBuf = Buffer.from(`${distSha}  nodekeep-dist.zip\n`)
  const buildInfoMap = {
    package_name: 'nodekeep',
    checkout_head: MAIN_SHA,
    short_sha: SHORT_SHA,
    event_sha: MAIN_SHA,
    pr_head: '',
    ref: 'refs/heads/main',
    event_name: 'workflow_dispatch',
    repository: TARGET_REPOSITORY,
    distribution_channel: 'stable',
    dist_zip_name: 'nodekeep-dist.zip',
    version: pkg.version,
    dist_file_count: String(manifest.count),
    license_sha256: sha256(licenseBuf),
    third_party_notices_sha256: sha256(noticesBuf),
    dist_manifest_sha256: manifest.sha256,
    dist_zip_sha256: distSha,
    distributable: 'true',
    distribution_note: 'Stable main build. Publication requires independent review and approval.',
  }
  const buildInfoBuf = Buffer.from(
    Object.entries(buildInfoMap)
      .map(([k, v]) => `${k}=${v}`)
      .join('\n') + '\n',
  )
  const expected = {
    dist: sha256(innerZip),
    shaFile: sha256(shaFileBuf),
    buildInfo: sha256(buildInfoBuf),
  }
  const outerZip = makeZip([
    { name: 'nodekeep-dist.zip', data: innerZip, method: 8 },
    { name: 'nodekeep-dist.zip.sha256', data: shaFileBuf, method: 8 },
    { name: 'dist-build-info.txt', data: buildInfoBuf, method: 8 },
  ])
  const outerDigest = `sha256:${sha256(outerZip)}`
  const artifact = {
    id: ARTIFACT_ID,
    name: `rust-dashboard-${MAIN_SHA}-${RUN_ATTEMPT}`,
    size_in_bytes: outerZip.length,
    digest: outerDigest,
    expired: false,
    created_at: '2026-12-16T10:04:30Z',
    updated_at: '2026-12-16T10:04:31Z',
    workflow_run: {
      id: RUN_ID,
      head_sha: MAIN_SHA,
      head_branch: 'main',
      repository_id: 1,
      head_repository_id: 1,
    },
  }
  const run = {
    id: RUN_ID,
    run_attempt: RUN_ATTEMPT,
    workflow_id: WORKFLOW_ID,
    name: 'Build stable Rust dashboard',
    path: '.github/workflows/dashboard-local.yml',
    event: 'workflow_dispatch',
    head_branch: 'main',
    head_sha: MAIN_SHA,
    status: 'completed',
    conclusion: 'success',
    repository: { full_name: TARGET_REPOSITORY },
    head_repository: { full_name: TARGET_REPOSITORY },
    html_url: `https://github.com/${TARGET_REPOSITORY}/actions/runs/${RUN_ID}`,
  }
  const jobs = [
    {
      id: 1,
      name: 'package',
      run_id: RUN_ID,
      run_attempt: RUN_ATTEMPT,
      status: 'completed',
      conclusion: 'success',
      head_sha: MAIN_SHA,
      started_at: '2026-12-16T10:00:00Z',
      completed_at: '2026-12-16T10:05:00Z',
    },
  ]
  const workflow = {
    id: WORKFLOW_ID,
    name: 'Build stable Rust dashboard',
    path: '.github/workflows/dashboard-local.yml',
    state: 'active',
  }
  return {
    repo: TARGET_REPOSITORY,
    mainSha: MAIN_SHA,
    pkg,
    tag: `v${pkg.version}`,
    licenseBuf,
    noticesBuf,
    notesBuf,
    workflowBuf,
    blobs,
    tree,
    innerZip,
    shaFileBuf,
    buildInfoBuf,
    buildInfoMap,
    expected,
    outerZip,
    outerDigest,
    artifact,
    run,
    attempt: { ...run },
    jobs,
    workflow,
    artifacts: [artifact],
    tags: new Map(),
    releases: [],
    latestId: null,
    nextReleaseId: 880001,
    nextAssetId: 990001,
    faults: {},
    requests: [],
    uploadRequests: [],
    spyRequests: [],
    uploads: [],
    apiAssetUploadAttempts: 0,
    baseUrl: '',
    uploadBaseUrl: '',
    spyBaseUrl: '',
  }
}

function makeMockServer(initialState) {
  const state = initialState
  const server = http.createServer(async (req, res) => {
    const rawUrl = req.url || '/'
    const url = new URL(rawUrl, 'http://127.0.0.1')
    const pathname = decodeURIComponent(url.pathname)
    const chunks = []
    for await (const c of req) chunks.push(c)
    const bodyBuf = Buffer.concat(chunks)
    const hasAuth = Boolean(req.headers.authorization)
    state.requests.push({
      method: req.method,
      pathname,
      query: url.search ? 'has-query' : '',
      hasAuth,
      contentType: req.headers['content-type'] || '',
      size: bodyBuf.length,
    })
    const sendJson = (status, obj) => {
      const s = JSON.stringify(obj)
      res.writeHead(status, { 'Content-Type': 'application/json; charset=utf-8' })
      res.end(s)
    }
    const notFound = () => sendJson(404, { message: 'Not Found' })
    const jsonBody = () => {
      try {
        return bodyBuf.length ? JSON.parse(bodyBuf.toString('utf8')) : {}
      } catch {
        return null
      }
    }
    const repoBase = `/repos/${state.repo}`
    const fault = state.faults
    const makeUploadUrl = (id) => {
      const override = typeof fault.uploadUrlFor === 'function' ? fault.uploadUrlFor(id) : undefined
      if (override !== undefined) return override
      return `${state.uploadBaseUrl}/repos/${state.repo}/releases/${id}/assets{?name,label}`
    }
    if (pathname === '/_simulation/approval') {
      if (fault.replaceArtifactAtApproval) state.artifact.id++
      const locked = Object.fromEntries(readOutputs(state.outputPath))
      return sendJson(200, {
        reviewer: 'independent-reviewer',
        owner: 'owner',
        approved: true,
        reviewed: true,
        digest: lockDigest(locked),
        ...fault.approval,
      })
    }
    if (!hasAuth && pathname === `${repoBase}/releases`) {
      const old = ['v3.32.5', 'v4.0.0-beta.14'].map((tag_name, i) => ({
        id: i + 1,
        tag_name,
        draft: false,
        assets: [],
      }))
      if (state.tag !== 'v4.0.0') old.push({ id: 3, tag_name: 'v4.0.0', draft: false, assets: [] })
      if (fault.missingPrevious) old.shift()
      if (fault.lostOld && state.latestId) old.pop()
      return sendJson(200, [...old, ...state.releases.filter((r) => !r.draft)])
    }
    if (!hasAuth && pathname.startsWith(`/${state.repo}/releases/download/${state.tag}/`)) {
      const upload = state.uploads.find((u) => pathname.endsWith('/' + u.name))
      if (!upload || !state.latestId) return notFound()
      return res.end(fault.badPublic ? 'corrupt' : upload.bytes)
    }
    const withFaultFields = (rel) => {
      if (!rel || typeof rel !== 'object') return rel
      const copy = { ...rel }
      if (typeof fault.releaseUploadUrl === 'function') {
        const v = fault.releaseUploadUrl(copy)
        if (v !== undefined) copy.upload_url = v
      }
      return copy
    }

    if (req.method === 'GET' && pathname === `${repoBase}/git/ref/heads/main`) {
      return sendJson(200, {
        ref: 'refs/heads/main',
        object: { sha: state.mainSha, type: 'commit' },
      })
    }
    if (req.method === 'GET' && pathname.startsWith(`${repoBase}/git/ref/tags/`)) {
      const tag = pathname.slice(`${repoBase}/git/ref/tags/`.length)
      if (!state.tags.has(tag)) return notFound()
      if (
        fault.tagDrift &&
        state.releases.some((r) => r.draft === true && r.assets?.length === 3)
      ) {
        if ((fault.tagDrift.skip ?? 0) > 0) fault.tagDrift.skip--
        else {
          return sendJson(200, {
            ref: `refs/tags/${tag}`,
            object: { sha: fault.tagDrift.sha || OTHER_SHA, type: 'commit' },
          })
        }
      }
      return sendJson(200, {
        ref: `refs/tags/${tag}`,
        object: { sha: state.tags.get(tag), type: 'commit' },
      })
    }
    if (req.method === 'POST' && pathname === `${repoBase}/git/refs`) {
      const b = jsonBody()
      if (!b || typeof b.ref !== 'string' || typeof b.sha !== 'string')
        return sendJson(422, { message: 'invalid ref payload' })
      const tag = b.ref.replace(/^refs\/tags\//, '')
      if (fault.tagCreate === 'null') return sendJson(201, { ref: b.ref, object: null })
      if (state.tags.has(tag)) return sendJson(422, { message: 'Reference already exists' })
      state.tags.set(tag, b.sha)
      return sendJson(201, { ref: b.ref, object: { sha: b.sha, type: 'commit' } })
    }
    if (req.method === 'GET' && pathname === `${repoBase}/actions/runs/${RUN_ID}`) {
      return sendJson(200, state.run)
    }
    if (
      req.method === 'GET' &&
      pathname === `${repoBase}/actions/runs/${RUN_ID}/attempts/${RUN_ATTEMPT}`
    ) {
      return sendJson(200, state.attempt)
    }
    if (
      req.method === 'GET' &&
      pathname === `${repoBase}/actions/runs/${RUN_ID}/attempts/${RUN_ATTEMPT}/jobs`
    ) {
      return sendJson(200, { total_count: state.jobs.length, jobs: state.jobs })
    }
    if (req.method === 'GET' && pathname === `${repoBase}/actions/workflows/${WORKFLOW_ID}`) {
      return sendJson(200, state.workflow)
    }
    if (req.method === 'GET' && pathname === `${repoBase}/actions/runs/${RUN_ID}/artifacts`) {
      return sendJson(200, { total_count: state.artifacts.length, artifacts: state.artifacts })
    }
    if (req.method === 'GET' && pathname.startsWith(`${repoBase}/actions/artifacts/`)) {
      const rest = pathname.slice(`${repoBase}/actions/artifacts/`.length)
      const [idPart, what] = rest.split('/')
      if (what === 'zip') {
        if (!hasAuth) return sendJson(401, { message: 'missing authorization' })
        if (req.headers.accept !== 'application/vnd.github+json')
          return sendJson(415, { message: 'unsupported artifact media type' })
        if (fault.artifactDownload === 'no-redirect') {
          res.writeHead(200, { 'Content-Type': 'application/zip' })
          return res.end(state.outerZip)
        }
        res.writeHead(302, {
          Location: `${state.baseUrl}/_blob/artifact/${idPart}?sig=${SIGNED_QUERY_SECRET}&sp=r&sv=2026-12-16`,
        })
        return res.end()
      }
      const id = Number(idPart)
      const found = state.artifacts.find((a) => a.id === id)
      if (!found) return notFound()
      if (fault.artifactByIdDigestMismatch)
        return sendJson(200, { ...found, digest: `sha256:${'0'.repeat(64)}` })
      return sendJson(200, found)
    }
    if (req.method === 'GET' && pathname.startsWith('/_blob/artifact/')) {
      if (fault.dropArtifactConnection) return res.destroy()
      if (hasAuth || req.headers.cookie || req.headers['proxy-authorization'])
        return sendJson(403, { message: 'credentials forwarded' })
      if (url.searchParams.get('sig') !== SIGNED_QUERY_SECRET || fault.expiredArtifact)
        return sendJson(403, { message: rawUrl })
      return (() => {
        res.writeHead(200, { 'Content-Type': 'application/zip' })
        res.end(state.outerZip)
      })()
    }
    if (req.method === 'GET' && pathname === `${repoBase}/git/trees/${state.mainSha}`) {
      return sendJson(200, { sha: state.mainSha, tree: state.tree, truncated: false })
    }
    if (req.method === 'GET' && pathname.startsWith(`${repoBase}/git/blobs/`)) {
      const sha = pathname.slice(`${repoBase}/git/blobs/`.length)
      const buf = state.blobs.get(sha)
      if (!buf) return notFound()
      return sendJson(200, { sha, encoding: 'base64', content: buf.toString('base64') })
    }
    if (req.method === 'GET' && pathname === `${repoBase}/releases`) {
      const page = Number(url.searchParams.get('page') || '1')
      return sendJson(200, page === 1 ? state.releases.map((r) => withFaultFields(r)) : [])
    }
    if (req.method === 'GET' && pathname === `${repoBase}/releases/latest`) {
      const rel = state.releases.find((r) => r.id === state.latestId && r.draft === false)
      if (!rel) return notFound()
      return sendJson(200, withFaultFields(rel))
    }
    if (req.method === 'GET' && pathname.startsWith(`${repoBase}/releases/`)) {
      const id = Number(pathname.slice(`${repoBase}/releases/`.length))
      const rel = state.releases.find((r) => r.id === id)
      if (!rel) return notFound()
      if (
        fault.prepublishDrift &&
        rel.draft === true &&
        Array.isArray(rel.assets) &&
        rel.assets.length === 3
      ) {
        if ((fault.prepublishDrift.skip ?? 0) > 0) fault.prepublishDrift.skip--
        else if (typeof fault.prepublishDrift.apply === 'function') {
          fault.prepublishDrift.applied = true
          return sendJson(
            200,
            withFaultFields(fault.prepublishDrift.apply(JSON.parse(JSON.stringify(rel)))),
          )
        }
      }
      if (
        fault.postPublishDrift &&
        rel.draft === false &&
        rel.published_at &&
        typeof fault.postPublishDrift.apply === 'function'
      ) {
        return sendJson(
          200,
          withFaultFields(fault.postPublishDrift.apply(JSON.parse(JSON.stringify(rel)))),
        )
      }
      const outRel = withFaultFields(rel)
      if (fault.uploadUrlOnByIdRead) {
        fault.uploadUrlOnByIdRead.calls = (fault.uploadUrlOnByIdRead.calls ?? 0) + 1
        if (fault.uploadUrlOnByIdRead.calls > (fault.uploadUrlOnByIdRead.skip ?? 0)) {
          outRel.upload_url = fault.uploadUrlOnByIdRead.url(rel.id)
        }
      }
      return sendJson(200, outRel)
    }
    if (req.method === 'POST' && pathname === `${repoBase}/releases`) {
      const b = jsonBody()
      if (fault.releaseCreate === 'conflict-422')
        return sendJson(422, { message: 'Validation Failed: tag_name already_exists' })
      if (fault.releaseCreate === 'bad-json') {
        res.writeHead(201, { 'Content-Type': 'application/json' })
        return res.end('{')
      }
      if (!b || typeof b.tag_name !== 'string')
        return sendJson(422, { message: 'invalid release payload' })
      if (state.releases.some((r) => r.tag_name === b.tag_name))
        return sendJson(422, { message: 'tag already exists' })
      const id = state.nextReleaseId++
      const rel = {
        id,
        tag_name: b.tag_name,
        target_commitish: b.target_commitish,
        name: b.name,
        body: b.body,
        draft: b.draft !== false,
        prerelease: Boolean(b.prerelease),
        published_at: null,
        html_url: `https://github.com/${state.repo}/releases/tag/untagged-${id}`,
        upload_url: makeUploadUrl(id),
        assets: [],
      }
      if (fault.releaseCreate === 'null-id') return sendJson(201, { ...rel, id: null })
      if (fault.releaseCreate === 'missing-id') {
        const withoutId = { ...rel }
        delete withoutId.id
        return sendJson(201, withoutId)
      }
      state.releases.push(rel)
      return sendJson(201, withFaultFields(rel))
    }
    if (
      req.method === 'POST' &&
      pathname.startsWith(`${repoBase}/releases/`) &&
      pathname.endsWith('/assets')
    ) {
      state.apiAssetUploadAttempts += 1
      return sendJson(500, { message: 'asset upload must use release upload_url host, not API' })
    }
    if (req.method === 'PATCH' && pathname.startsWith(`${repoBase}/releases/`)) {
      const relId = Number(pathname.slice(`${repoBase}/releases/`.length))
      const rel = state.releases.find((r) => r.id === relId)
      if (!rel) return notFound()
      const b = jsonBody()
      if (fault.patch === 'fail-before')
        return sendJson(500, { message: 'simulated patch failure before apply' })
      if (fault.patch === 'null-response' && !fault.patchApplied) {
        fault.patchApplied = true
        return sendJson(200, { id: null })
      }
      if (b?.draft === false) {
        rel.draft = false
        rel.prerelease = Boolean(b.prerelease)
        rel.published_at = '2026-12-16T11:00:00Z'
        rel.html_url = `https://github.com/${state.repo}/releases/tag/${rel.tag_name}`
        if (b.make_latest === true) state.latestId = rel.id
      }
      if (fault.patch === 'fail-after-apply') {
        res.destroy()
        return
      }
      return sendJson(200, rel)
    }
    if (req.method === 'GET' && pathname === `${repoBase}/releases/tags/${state.tag}`) {
      const rel = state.releases.find((r) => r.tag_name === state.tag && r.draft === false)
      return rel ? sendJson(200, rel) : notFound()
    }
    return notFound()
  })
  return { server, state }
}

// Separate upload host (simulates uploads.github.com): receives only release asset uploads
// using the draft's upload_url template; the API host must never receive asset uploads.
function makeUploadServer(initialState) {
  const state = initialState
  const server = http.createServer(async (req, res) => {
    const rawUrl = req.url || '/'
    const url = new URL(rawUrl, 'http://127.0.0.1')
    const pathname = decodeURIComponent(url.pathname)
    const chunks = []
    for await (const c of req) chunks.push(c)
    const bodyBuf = Buffer.concat(chunks)
    state.uploadRequests.push({
      method: req.method,
      pathname,
      rawUrl,
      query: url.search,
      assetNameQuery: url.searchParams.get('name'),
      hasAuth: Boolean(req.headers.authorization),
      contentType: req.headers['content-type'] || '',
      size: bodyBuf.length,
    })
    const sendJson = (status, obj) => {
      const s = JSON.stringify(obj)
      res.writeHead(status, { 'Content-Type': 'application/json; charset=utf-8' })
      res.end(s)
    }
    const notFound = () => sendJson(404, { message: 'Not Found' })
    const repoBase = `/repos/${state.repo}`
    const fault = state.faults
    if (
      req.method !== 'POST' ||
      !pathname.startsWith(`${repoBase}/releases/`) ||
      !pathname.endsWith('/assets')
    ) {
      return notFound()
    }
    const rest = pathname.slice(`${repoBase}/releases/`.length)
    const parts = rest.split('/')
    if (parts.length !== 2 || parts[1] !== 'assets') return notFound()
    const relId = Number(parts[0])
    const rel = state.releases.find((r) => r.id === relId)
    if (!rel) return notFound()
    const name = url.searchParams.get('name') || ''
    if (!name) return sendJson(422, { message: 'missing asset name' })
    if (rel.assets.some((a) => a.name === name)) return sendJson(422, { message: 'already_exists' })
    const redirect = fault.uploadRedirect?.[name] ?? fault.uploadRedirectAll
    if (redirect) {
      res.writeHead(302, { Location: redirect })
      return res.end()
    }
    const f = fault.upload?.[name]
    if (f === 'fail-before-store')
      return sendJson(500, { message: 'simulated upload failure before store' })
    if (f === 'null-id') {
      state.uploads.push({ name, size: bodyBuf.length })
      return sendJson(201, {
        id: null,
        name,
        size: bodyBuf.length,
        digest: `sha256:${sha256(bodyBuf)}`,
        state: 'uploaded',
      })
    }
    const asset = {
      id: state.nextAssetId++,
      name,
      size: bodyBuf.length,
      digest: `sha256:${sha256(bodyBuf)}`,
      state: 'uploaded',
      content_type: req.headers['content-type'] || '',
      browser_download_url: `https://github.com/${state.repo}/releases/download/${rel.tag_name}/${name}`,
    }
    state.uploads.push({ name, size: bodyBuf.length, id: asset.id, bytes: bodyBuf })
    if (f === 'fail-after-store') {
      rel.assets.push(asset)
      res.destroy()
      return
    }
    rel.assets.push(asset)
    if (f === 'wrong-digest') return sendJson(201, { ...asset, digest: `sha256:${'0'.repeat(64)}` })
    if (f === 'wrong-size') return sendJson(201, { ...asset, size: asset.size + 1 })
    return sendJson(201, asset)
  })
  return { server, state }
}

// Records any request that should never receive credentials (e.g. redirect target / wrong host).
function makeSpyServer(initialState) {
  const state = initialState
  const server = http.createServer(async (req, res) => {
    const chunks = []
    for await (const c of req) chunks.push(c)
    state.spyRequests.push({
      method: req.method,
      url: req.url || '/',
      hasAuth: Boolean(req.headers.authorization),
      size: Buffer.concat(chunks).length,
    })
    res.writeHead(200, { 'Content-Type': 'text/plain' })
    res.end('spy')
  })
  return { server, state }
}

const listenServer = (server) =>
  new Promise((resolveListen) => server.listen(0, '127.0.0.1', resolveListen))
const closeServer = async (server) => {
  server.closeAllConnections?.()
  await new Promise((resolveClose) => server.close(resolveClose))
}

async function withServer(state, fn) {
  const spy = makeSpyServer(state)
  await listenServer(spy.server)
  state.spyBaseUrl = `http://127.0.0.1:${spy.server.address().port}`
  const upload = makeUploadServer(state)
  await listenServer(upload.server)
  state.uploadBaseUrl = `http://127.0.0.1:${upload.server.address().port}`
  const { server } = makeMockServer(state)
  await listenServer(server)
  state.baseUrl = `http://127.0.0.1:${server.address().port}`
  try {
    return await fn(state.baseUrl, state)
  } finally {
    await closeServer(server)
    await closeServer(upload.server)
    await closeServer(spy.server)
  }
}

function baseEnv(fixture, apiBase, tmpDir) {
  fixture.outputPath = join(tmpDir, 'out.txt')
  return {
    GITHUB_REPOSITORY: TARGET_REPOSITORY,
    GITHUB_EVENT_NAME: 'workflow_dispatch',
    GITHUB_REF: 'refs/heads/main',
    GITHUB_SHA: fixture.mainSha,
    GH_TOKEN: TEST_TOKEN,
    GITHUB_OUTPUT: join(tmpDir, 'out.txt'),
    GITHUB_STEP_SUMMARY: join(tmpDir, 'summary.md'),
    VERIFY_RUN_ID: String(RUN_ID),
    VERIFY_RUN_ATTEMPT: String(RUN_ATTEMPT),
    EXPECTED_DIST_SHA256: fixture.expected.dist,
    EXPECTED_SHA256_FILE_SHA256: fixture.expected.shaFile,
    EXPECTED_BUILD_INFO_SHA256: fixture.expected.buildInfo,
    CONFIRM_REPOSITORY: TARGET_REPOSITORY,
    CONFIRM_TAG: fixture.tag,
    CONFIRM_SHA: fixture.mainSha,
    APPROVAL_RECORD,
    NK_API_BASE: apiBase,
    NK_OFFLINE_SELFTEST: '1',
  }
}

function readOutputs(path) {
  const text = readFileSync(path, 'utf8')
  const map = new Map()
  for (const line of text.split('\n')) {
    if (!line) continue
    const i = line.indexOf('=')
    map.set(line.slice(0, i), line.slice(i + 1))
  }
  return map
}

// Real YAML parsing of the checked-in workflows: use the `yaml` package already pinned
// in the frozen pnpm lockfile (transitive store) without adding a repo dependency.
let releaseWorkflow = null
let verifyWorkflow = null
async function loadRealYamlParser() {
  try {
    return await import('yaml')
  } catch {
    // pnpm does not hoist transitive packages to the root node_modules; resolve from the frozen store.
  }
  const pnpmRoot = join(REPO_ROOT, 'node_modules/.pnpm')
  const candidates = []
  if (existsSync(pnpmRoot)) {
    for (const d of readdirSync(pnpmRoot).filter((x) => /^yaml@/.test(x))) {
      candidates.push(join(pnpmRoot, d, 'node_modules/yaml/dist/index.js'))
    }
    candidates.push(join(pnpmRoot, 'node_modules/yaml/dist/index.js'))
  }
  candidates.push(join(REPO_ROOT, 'node_modules/yaml/dist/index.js'))
  for (const p of candidates) {
    if (existsSync(p)) return await import(pathToFileURL(p).href)
  }
  throw new Error('real YAML parser (yaml package from frozen pnpm lockfile) is not available')
}

const INPUT_ENV_BY_NAME = {
  verify_run_id: 'VERIFY_RUN_ID',
  verify_run_attempt: 'VERIFY_RUN_ATTEMPT',
  expected_dist_sha256: 'EXPECTED_DIST_SHA256',
  expected_sha256_file_sha256: 'EXPECTED_SHA256_FILE_SHA256',
  expected_build_info_sha256: 'EXPECTED_BUILD_INFO_SHA256',
  confirm_repository: 'CONFIRM_REPOSITORY',
  confirm_tag: 'CONFIRM_TAG',
  confirm_sha: 'CONFIRM_SHA',
  approval_record: 'APPROVAL_RECORD',
}

function findWorkflowStep(workflow, jobId) {
  const job = workflow?.jobs?.[jobId]
  if (!job || !Array.isArray(job.steps)) return null
  if (jobId === 'preflight') return job.steps.find((s) => s && s.id === 'lock')
  return job.steps.find(
    (s) => s && typeof s.run === 'string' && s.run.includes('nk-release.mjs publish'),
  )
}

function computeWorkflowJobOutputs(workflow, stepOutputsMap) {
  const def = workflow?.jobs?.preflight?.outputs
  if (!def || typeof def !== 'object') return new Map()
  const map = new Map()
  for (const [key, expr] of Object.entries(def)) {
    const m = /^\$\{\{\s*steps\.lock\.outputs\.([a-z0-9_]+)\s*\}\}$/.exec(String(expr).trim())
    map.set(key, m ? String(stepOutputsMap.get(m[1]) ?? '') : '')
  }
  return map
}

function evaluateWorkflowEnvExpression(expr, { baseEnv, jobOutputs }) {
  const s = typeof expr === 'string' ? expr.trim() : ''
  let m = /^\$\{\{\s*inputs\.([a-z0-9_]+)\s*\}\}$/.exec(s)
  if (m) {
    const envKey = INPUT_ENV_BY_NAME[m[1]]
    return envKey ? (baseEnv[envKey] ?? '') : ''
  }
  if (/^\$\{\{\s*github\.token\s*\}\}$/.test(s)) return baseEnv.GH_TOKEN ?? ''
  m = /^\$\{\{\s*needs\.preflight\.outputs\.([a-z0-9_]+)\s*\}\}$/.exec(s)
  if (m) return jobOutputs?.get(m[1]) ?? ''
  // Only recognized workflow expressions are accepted; literal/hand-filled env is ignored
  // so the offline simulation cannot bypass the step->job->publish wiring.
  return ''
}

// Render a job step's env exclusively from the parsed workflow definitions (step outputs are
// mapped through jobs.preflight.outputs and publish env expressions). Unknown/missing
// mappings become empty values so the script refuses instead of using hand-filled env.
function renderJobStepEnv(
  workflow,
  jobId,
  baseEnv,
  { stepOutputs = new Map(), overrides = {} } = {},
) {
  const step = findWorkflowStep(workflow, jobId)
  assert(step && step.env && typeof step.env === 'object', `workflow ${jobId} step env missing`)
  const jobOutputs =
    jobId === 'publish' ? computeWorkflowJobOutputs(workflow, stepOutputs) : new Map()
  const rendered = {}
  for (const [key, expr] of Object.entries(step.env)) {
    rendered[key] = evaluateWorkflowEnvExpression(expr, { baseEnv, jobOutputs })
  }
  const out = {}
  for (const [k, v] of Object.entries(baseEnv)) {
    if (k in rendered) continue
    if (k.startsWith('GITHUB_') || k.startsWith('NK_') || k.startsWith('RUNNER_')) out[k] = v
  }
  for (const [k, v] of Object.entries(rendered)) out[k] = v
  for (const [k, v] of Object.entries(overrides)) out[k] = v
  return out
}

function makePublishEnv(baseEnv, stepOutputs, overrides = {}) {
  return renderJobStepEnv(releaseWorkflow, 'publish', baseEnv, { stepOutputs, overrides })
}

function assertNoSecrets(ioLogs, summaries) {
  for (const s of [...ioLogs, ...summaries]) {
    assert(!s.includes(TEST_TOKEN), 'token leaked into logs/summary')
    assert(!s.includes(SIGNED_QUERY_SECRET), 'signed URL query secret leaked into logs/summary')
    assert(!/sig=/.test(s), 'signed query parameter leaked into logs/summary')
  }
}
function summaryText(env) {
  return env.GITHUB_STEP_SUMMARY && existsSync(env.GITHUB_STEP_SUMMARY)
    ? readFileSync(env.GITHUB_STEP_SUMMARY, 'utf8')
    : ''
}
const mutating = (state) => state.requests.filter((r) => r.method !== 'GET')

// ---------- release workflow tests ----------
async function runReleaseTests() {
  const tmp = mkdtempSync(join(tmpdir(), 'nk-selftest-release-'))
  try {
    const yaml = await loadRealYamlParser()
    releaseWorkflow = yaml.parse(
      readFileSync(join(REPO_ROOT, '.github/workflows/release.yml'), 'utf8'),
    )
    verifyWorkflow = yaml.parse(
      readFileSync(join(REPO_ROOT, '.github/workflows/verify.yml'), 'utf8'),
    )
    await withServer(makeFixture(REPO_ROOT), async (apiBase) => {
      const endpoint = `${apiBase}/repos/${TARGET_REPOSITORY}/actions/artifacts/${ARTIFACT_ID}/zip`
      const headers = { Authorization: `Bearer ${TEST_TOKEN}` }
      const wrong = await fetch(endpoint, {
        headers: { ...headers, Accept: 'application/octet-stream' },
        redirect: 'manual',
      })
      assert.equal(wrong.status, 415)
      check('artifact API rejects octet-stream with HTTP 415')
      const redirect = await fetch(endpoint, {
        headers: { ...headers, Accept: 'application/vnd.github+json' },
        redirect: 'manual',
      })
      assert.equal(redirect.status, 302)
      const location = redirect.headers.get('location')
      assert(new URL(location).origin === apiBase)
      const forwarded = await fetch(location, { headers, redirect: 'manual' })
      assert.equal(forwarded.status, 403)
      check('signed artifact endpoint rejects forwarded credentials')
    })
    // Normal preflight + publish
    {
      const fixture = makeFixture(REPO_ROOT)
      await withServer(fixture, async (apiBase, state) => {
        const rawEnv = baseEnv(fixture, apiBase, tmp)
        const env = renderJobStepEnv(releaseWorkflow, 'preflight', rawEnv)
        const logs = []
        const io = { log: (...a) => logs.push(a.join(' ')) }
        const pre = await runPreflight({
          env,
          repoRoot: REPO_ROOT,
          io,
          apiBase,
          offlineTest: true,
          allowedUploadOrigin: state.uploadBaseUrl,
        })
        assert.equal(pre.locked.main_sha, MAIN_SHA)
        assert.equal(pre.locked.verify_workflow_path, '.github/workflows/dashboard-local.yml')
        assert.equal(pre.locked.verify_workflow_id, String(WORKFLOW_ID))
        assert.equal(pre.locked.verify_workflow_blob_sha, gitBlobSha1(fixture.workflowBuf))
        assert.equal(pre.locked.verify_run_id, String(RUN_ID))
        assert.equal(pre.locked.verify_run_attempt, String(RUN_ATTEMPT))
        assert.equal(pre.locked.verify_artifact_id, String(ARTIFACT_ID))
        assert.equal(pre.locked.expected_dist_sha256, fixture.expected.dist)
        assert.equal(pre.locked.notes_path, 'docs/release-notes.md')
        assert.equal(pre.locked.notes_blob_sha, gitBlobSha1(fixture.notesBuf))
        assert.equal(mutating(state).length, 0, 'preflight must not write')
        const blobReq = state.requests.find((r) => r.pathname.startsWith('/_blob/'))
        assert(
          blobReq && !blobReq.hasAuth,
          'signed artifact download must not forward Authorization',
        )
        assert(
          state.requests.filter((r) => r.pathname.startsWith('/repos/')).every((r) => r.hasAuth),
          'API requests must carry Authorization',
        )
        const summary = readFileSync(env.GITHUB_STEP_SUMMARY, 'utf8')
        assert(
          summary.includes(MAIN_SHA) &&
            summary.includes(String(ARTIFACT_ID)) &&
            summary.includes(APPROVAL_RECORD),
        )
        assert(summary.includes('External prerequisites are NOT verifiable'))
        const outputs = readOutputs(env.GITHUB_OUTPUT)
        assert.deepEqual(
          [...outputs.keys()].sort(),
          [...LOCKED_OUTPUT_KEYS].sort(),
          'preflight GITHUB_OUTPUT must contain exactly the 29 locked output keys',
        )
        assert.equal(outputs.get('main_sha'), MAIN_SHA)
        assert.equal(outputs.get('verify_workflow_path'), '.github/workflows/dashboard-local.yml')
        assert.equal(outputs.get('verify_run_attempt'), String(RUN_ATTEMPT))
        check(
          'preflight resolves/locks explicit objects read-only and writes approval summary (no writes, no auth on signed blob download)',
        )

        const pubEnv = makePublishEnv(env, outputs, {
          GITHUB_OUTPUT: join(tmp, 'pub-out.txt'),
          GITHUB_STEP_SUMMARY: join(tmp, 'pub-summary.md'),
        })
        for (const key of LOCKED_OUTPUT_KEYS) {
          const lockedName = `LOCKED_${key.toUpperCase()}`
          assert.equal(
            pubEnv[lockedName],
            outputs.get(key),
            `workflow three-layer pass-through mismatch for ${key}`,
          )
          assert.ok(outputs.get(key), `preflight output ${key} missing/empty`)
          assert.equal(
            env[key] ?? env[lockedName],
            undefined,
            `input env must not pre-fill locked output ${key}`,
          )
        }
        const pub = await runPublish({
          env: pubEnv,
          repoRoot: REPO_ROOT,
          io,
          apiBase,
          offlineTest: true,
          allowedUploadOrigin: state.uploadBaseUrl,
        })
        assert.equal(pub.status, 'published')
        assert.equal(state.tags.get(fixture.tag), MAIN_SHA)
        assert.equal(state.releases.length, 1)
        const rel = state.releases[0]
        assert.equal(state.latestId, rel.id)
        assert.equal(rel.draft, false)
        assert.equal(rel.prerelease, false)
        assert.equal(rel.assets.length, 3)
        assert.deepEqual(rel.assets.map((a) => a.name).sort(), [...ARTIFACT_FILES].sort())
        assert.equal(
          rel.assets.find((a) => a.name === 'nodekeep-dist.zip').digest,
          `sha256:${fixture.expected.dist}`,
        )
        assert.equal(
          rel.assets.find((a) => a.name === 'nodekeep-dist.zip.sha256').digest,
          `sha256:${fixture.expected.shaFile}`,
        )
        assert.equal(
          rel.assets.find((a) => a.name === 'dist-build-info.txt').digest,
          `sha256:${fixture.expected.buildInfo}`,
        )
        assert.equal(
          rel.html_url,
          `https://github.com/${TARGET_REPOSITORY}/releases/tag/${fixture.tag}`,
        )
        assert.equal(
          state.requests.filter((r) => r.pathname.includes('/releases/download/') && !r.hasAuth)
            .length,
          3,
        )
        assert.equal(
          state.requests.filter((r) => r.pathname.startsWith('/_blob/artifact/')).length,
          2,
        )
        const muts = mutating(state)
        // Asset uploads go to the separate upload host via the draft's upload_url template,
        // never to the API host.
        assert.deepEqual(
          muts.map((m) => m.method),
          ['POST', 'POST', 'PATCH'],
        )
        assert.equal(muts[0].pathname, `/repos/${TARGET_REPOSITORY}/git/refs`)
        assert.equal(muts[1].pathname, `/repos/${TARGET_REPOSITORY}/releases`)
        assert.equal(muts[2].pathname, `/repos/${TARGET_REPOSITORY}/releases/${rel.id}`)
        assert.equal(state.apiAssetUploadAttempts, 0, 'API host must not receive asset uploads')
        assert.equal(
          state.spyRequests.length,
          0,
          'unexpected host/redirect target must not be contacted',
        )
        assert.equal(
          state.uploadRequests.length,
          3,
          'upload host must receive exactly three asset uploads',
        )
        assert.deepEqual(
          state.uploadRequests.map((r) => r.assetNameQuery).sort(),
          [...ARTIFACT_FILES].sort(),
        )
        for (const r of state.uploadRequests) {
          assert.equal(r.method, 'POST')
          assert.equal(r.pathname, `/repos/${TARGET_REPOSITORY}/releases/${rel.id}/assets`)
          assert.equal(r.hasAuth, true, 'authorized upload host should receive the token')
          assert.match(r.rawUrl, /\?name=[A-Za-z0-9._-]+$/, 'asset name must be query-encoded')
        }
        assert.deepEqual(
          state.uploadRequests.map((r) => r.size).sort((a, b) => a - b),
          [fixture.buildInfoBuf.length, fixture.shaFileBuf.length, fixture.innerZip.length].sort(
            (a, b) => a - b,
          ),
          'three uploaded assets must be byte-for-byte the expected artifact bytes',
        )
        // publish by ID: no tag-based PATCH
        assert(!muts.some((m) => m.method === 'PATCH' && /tags|untagged/.test(m.pathname)))
        const pubSummary = readFileSync(pubEnv.GITHUB_STEP_SUMMARY, 'utf8')
        assert(pubSummary.includes(String(rel.id)) && pubSummary.includes(MAIN_SHA))
        assert.match(pubSummary, /^- created tag /m)
        assert.doesNotMatch(pubSummary, /Resume:/i)
        assertNoSecrets(logs, [
          summary,
          pubSummary,
          readFileSync(pubEnv.GITHUB_STEP_SUMMARY, 'utf8'),
        ])
        check(
          'publish creates tag, draft via response ID, uploads 3 assets once, verifies by ID and publishes by ID',
        )
        assert(
          !JSON.stringify(pub).includes(TEST_TOKEN) &&
            !JSON.stringify(pub).includes(SIGNED_QUERY_SECRET),
        )
        assert(!state.requests.some((r) => r.pathname.startsWith('/_blob/') && r.hasAuth))
      })
    }

    // Workflow mapping negatives: missing or wrongly mapped outputs must refuse before writes,
    // even when inputs are present; publish env is derived only from parsed release.yml.
    {
      const expectWorkflowMappingReject = async (name, mutateWorkflow, mutateOutputs, pattern) => {
        const fixture = makeFixture(REPO_ROOT)
        await withServer(fixture, async (apiBase, state) => {
          const rawEnv = baseEnv(fixture, apiBase, tmp)
          const preEnv = renderJobStepEnv(releaseWorkflow, 'preflight', rawEnv)
          const logs = []
          const io = { log: (...a) => logs.push(a.join(' ')) }
          await runPreflight({
            env: preEnv,
            repoRoot: REPO_ROOT,
            io,
            apiBase,
            offlineTest: true,
            allowedUploadOrigin: state.uploadBaseUrl,
          })
          const outputs = readOutputs(preEnv.GITHUB_OUTPUT)
          if (mutateOutputs) mutateOutputs(outputs)
          const wf = JSON.parse(JSON.stringify(releaseWorkflow))
          if (mutateWorkflow) mutateWorkflow(wf)
          const suffix = `${Date.now()}-${Math.random().toString(36).slice(2)}`
          const pubEnv = renderJobStepEnv(wf, 'publish', preEnv, {
            stepOutputs: outputs,
            overrides: {
              GITHUB_OUTPUT: join(tmp, `map-out-${suffix}.txt`),
              GITHUB_STEP_SUMMARY: join(tmp, `map-summary-${suffix}.md`),
            },
          })
          await expectRejects(
            `workflow mapping rejected: ${name}`,
            () =>
              runPublish({
                env: pubEnv,
                repoRoot: REPO_ROOT,
                io,
                apiBase,
                offlineTest: true,
                allowedUploadOrigin: state.uploadBaseUrl,
              }),
            pattern,
          )
          assert.equal(
            mutating(state).length,
            0,
            `${name}: mapping failure must happen before writes`,
          )
          assert.equal(state.uploadRequests.length, 0, `${name}: no upload requests`)
          assert.equal(state.spyRequests.length, 0, `${name}: no unauthorized host requests`)
          assertNoSecrets(logs, [])
        })
      }
      await expectWorkflowMappingReject(
        'preflight job outputs missing main_sha',
        (wf) => {
          delete wf.jobs.preflight.outputs.main_sha
        },
        null,
        /missing locked preflight output|locked main_sha/,
      )
      await expectWorkflowMappingReject(
        'preflight job output main_sha mapped to wrong step output',
        (wf) => {
          wf.jobs.preflight.outputs.main_sha = '${{ steps.lock.outputs.tag }}'
        },
        null,
        /locked main_sha|mismatch|invalid/,
      )
      await expectWorkflowMappingReject(
        'publish env consumes wrong job output',
        (wf) => {
          const step = findWorkflowStep(wf, 'publish')
          step.env.LOCKED_VERIFY_RUN_ID = '${{ needs.preflight.outputs.tag }}'
        },
        null,
        /locked verify_run_id|mismatch|invalid/,
      )
      await expectWorkflowMappingReject(
        'publish env missing mapped locked output',
        (wf) => {
          const step = findWorkflowStep(wf, 'publish')
          delete step.env.LOCKED_APPROVAL_RECORD
        },
        null,
        /missing locked preflight output/,
      )
      await expectWorkflowMappingReject(
        'preflight step output missing verify_artifact_id',
        null,
        (outputs) => {
          outputs.delete('verify_artifact_id')
        },
        /missing locked preflight output/,
      )
      await expectWorkflowMappingReject(
        'preflight job output verify_artifact_id mapped to wrong key',
        (wf) => {
          wf.jobs.preflight.outputs.verify_artifact_id =
            '${{ steps.lock.outputs.verify_artifact_name }}'
        },
        null,
        /locked verify_artifact_id|invalid/,
      )
      await expectWorkflowMappingReject(
        'publish env hand-filled literal instead of needs.preflight.outputs',
        (wf) => {
          const step = findWorkflowStep(wf, 'publish')
          step.env.LOCKED_MAIN_SHA = MAIN_SHA
        },
        null,
        /missing locked preflight output/,
      )
    }

    // Upload URL template / asset name encoding direct validation (production target strictness).
    {
      const template123 = `https://uploads.github.com/repos/${TARGET_REPOSITORY}/releases/123/assets{?name,label}`
      const opts123 = { repo: TARGET_REPOSITORY, releaseId: 123 }
      assert.equal(validateUploadUrlTemplate(template123, opts123), template123)
      assert.equal(
        expandAssetUploadUrl(template123, 'nodekeep-dist.zip'),
        `https://uploads.github.com/repos/${TARGET_REPOSITORY}/releases/123/assets?name=nodekeep-dist.zip`,
      )
      assert.equal(
        expandAssetUploadUrl(template123, 'dist info+1.txt'),
        `https://uploads.github.com/repos/${TARGET_REPOSITORY}/releases/123/assets?name=dist%20info%2B1.txt`,
      )
      const uploadRejects = [
        ['missing upload_url', null, opts123],
        ['empty upload_url', '', opts123],
        ['http upload_url in production', template123.replace('https://', 'http://'), opts123],
        [
          'wrong upload host in production',
          template123.replace('uploads.github.com', 'example.invalid'),
          opts123,
        ],
        [
          'lookalike upload host',
          template123.replace('uploads.github.com', 'uploads.github.com.evil.invalid'),
          opts123,
        ],
        [
          'upload host with port',
          template123.replace('uploads.github.com', 'uploads.github.com:444'),
          opts123,
        ],
        [
          'upload_url with credentials',
          template123.replace('https://', 'https://user:pass@'),
          opts123,
        ],
        [
          'upload_url wrong repo',
          template123.replace(TARGET_REPOSITORY, 'suming1992/other'),
          opts123,
        ],
        [
          'upload_url wrong release id',
          template123.replace('/releases/123/', '/releases/124/'),
          opts123,
        ],
        [
          'upload_url wrong path',
          template123.replace('/assets{?name,label}', '/assets-other{?name,label}'),
          opts123,
        ],
        ['upload_url missing template suffix', template123.replace('{?name,label}', ''), opts123],
        [
          'upload_url extra template braces',
          template123.replace('/assets{?name,label}', '/assets/{?name,label}'),
          opts123,
        ],
        [
          'upload_url query in base',
          template123.replace('/assets{?name,label}', '/assets?x=1{?name,label}'),
          opts123,
        ],
        [
          'upload_url fragment in base',
          template123.replace('/assets{?name,label}', '/assets#frag{?name,label}'),
          opts123,
        ],
        [
          'upload_url missing release id',
          template123.replace('/releases/123/', '/releases//'),
          opts123,
        ],
      ]
      for (const [name, url, opts] of uploadRejects) {
        await expectRejects(`upload_url validation rejected: ${name}`, () =>
          validateUploadUrlTemplate(url, opts),
        )
      }
      await expectRejects('upload_url offline wrong allowed origin', () =>
        validateUploadUrlTemplate(
          `http://127.0.0.1:1234/repos/${TARGET_REPOSITORY}/releases/123/assets{?name,label}`,
          {
            repo: TARGET_REPOSITORY,
            releaseId: 123,
            offlineTest: true,
            allowedUploadOrigin: 'http://127.0.0.1:9999',
          },
        ),
      )
      await expectRejects('upload_url offline missing allowed origin', () =>
        validateUploadUrlTemplate(
          `http://127.0.0.1:1234/repos/${TARGET_REPOSITORY}/releases/123/assets{?name,label}`,
          { repo: TARGET_REPOSITORY, releaseId: 123, offlineTest: true },
        ),
      )
      for (const badName of ['', 'a/b', 'a\\b', '..', 'bad\u0007name', 'x'.repeat(129)]) {
        await expectRejects(`asset upload name rejected: ${JSON.stringify(badName)}`, () => {
          expandAssetUploadUrl(template123, badName)
        })
      }
    }

    // Preflight rejections
    const preflightReject = async (name, mutate, envMutate, pattern, editDist) => {
      const fixture = makeFixture(REPO_ROOT, editDist)
      await withServer(fixture, async (apiBase, state) => {
        if (mutate) mutate(state)
        const env = baseEnv(fixture, apiBase, tmp)
        if (envMutate) envMutate(env, fixture, state)
        const logs = []
        await expectRejects(
          `preflight rejected: ${name}`,
          () =>
            runPreflight({
              env,
              repoRoot: REPO_ROOT,
              io: { log: (...a) => logs.push(a.join(' ')) },
              apiBase,
              offlineTest: true,
              allowedUploadOrigin: state.uploadBaseUrl,
            }),
          pattern,
        )
        assert.equal(mutating(state).length, 0, `${name}: preflight must never mutate`)
        assertNoSecrets(logs, [])
      })
    }
    await expectRejects(
      'publication hard lock even with caller approval',
      () => runPublish({ env: { APPROVAL_RECORD: APPROVAL_RECORD } }),
      /publication locked/,
    )
    await expectRejects(
      'simulation rejects non-loopback API before any request',
      () =>
        runPublish({
          env: {},
          offlineTest: true,
          apiBase: 'https://example.invalid',
          allowedUploadOrigin: 'http://127.0.0.1:1',
        }),
      /loopback only/,
    )
    await expectRejects(
      'simulation rejects non-loopback upload origin before any request',
      () =>
        runPreflight({
          env: {},
          offlineTest: true,
          apiBase: 'http://127.0.0.1:1',
          allowedUploadOrigin: 'http://192.0.2.1:1',
        }),
      /loopback only/,
    )
    await preflightReject(
      'expired signed artifact URL does not leak its path or signature',
      (s) => {
        s.faults.expiredArtifact = true
      },
      null,
      /^artifact download failed with HTTP 403$/,
    )
    await preflightReject(
      'signed artifact transport errors omit the entire URL',
      (s) => {
        s.faults.dropArtifactConnection = true
      },
      null,
      /^signed artifact request failed$/,
    )
    await preflightReject('different workers', null, null, /worker mismatch/, (files) =>
      files.set('nodekeep-beta-sw.js', Buffer.from('different worker')),
    )
    for (const file of ['boot.js', 'dashboard.js', 'dashboard_bg.wasm']) {
      await preflightReject(
        `missing ${file}`,
        null,
        null,
        new RegExp(`missing ${file.replace('.', '\\.')}`),
        (files) => files.delete(`assets/01234567890123456789/${file}`),
      )
    }
    for (const path of ['README.md', 'THIRD_PARTY_NOTICES.md', 'app-rust/b/version']) {
      await preflightReject(
        `stale ${path}`,
        (s) => {
          const entry = s.tree.find((e) => e.path === path)
          const stale = Buffer.from('0.0.0')
          entry.sha = gitBlobSha1(stale)
          s.blobs.set(entry.sha, stale)
        },
        null,
        /version mismatch|untracked/,
      )
    }
    await preflightReject(
      'Vue workflow',
      (s) => {
        s.run.path = '.github/workflows/verify.yml'
      },
      null,
      /workflow path/,
    )
    await preflightReject(
      'push build',
      (s) => {
        s.run.event = 'push'
      },
      null,
      /workflow_dispatch/,
    )
    await preflightReject(
      'job from another run',
      (s) => {
        s.jobs[0].run_id++
      },
      null,
      /package job/,
    )
    await preflightReject(
      'artifact from another attempt',
      (s) => {
        s.artifact.name += '2'
      },
      null,
      /exactly one/,
    )
    await preflightReject(
      'legacy dist.zip inside a Rust artifact',
      (s) => {
        s.outerZip = makeZip([
          { name: 'dist.zip', data: s.innerZip },
          { name: 'dist.zip.sha256', data: s.shaFileBuf },
          { name: 'dist-build-info.txt', data: s.buildInfoBuf },
        ])
        s.artifact.size_in_bytes = s.outerZip.length
        s.artifact.digest = `sha256:${sha256(s.outerZip)}`
      },
      null,
      /unexpected or missing/,
    )
    for (const [field, value, pattern] of [
      ['repository', 'other/repo', /repository/],
      ['distribution_channel', 'prerelease', /not stable/],
      ['dist_zip_name', 'dist.zip', /archive name/],
      ['version', '0.0.0-local', /version/],
      ['event_name', 'push', /manual build/],
      ['distribution_note', 'Internal verification only', /distribution note/],
    ]) {
      await preflightReject(
        `Rust metadata drift in ${field}`,
        (s) => {
          const info = { ...s.buildInfoMap, [field]: value }
          s.buildInfoBuf = Buffer.from(
            Object.entries(info)
              .map(([k, v]) => `${k}=${v}\n`)
              .join(''),
          )
          s.outerZip = makeZip([
            { name: ARTIFACT_FILES[0], data: s.innerZip },
            { name: ARTIFACT_FILES[1], data: s.shaFileBuf },
            { name: ARTIFACT_FILES[2], data: s.buildInfoBuf },
          ])
          s.expected.buildInfo = sha256(s.buildInfoBuf)
          s.artifact.size_in_bytes = s.outerZip.length
          s.artifact.digest = `sha256:${sha256(s.outerZip)}`
        },
        null,
        pattern,
      )
    }
    await preflightReject(
      'unrenamed repository',
      (s) => {
        s.repo = 'suming1992/zashboard'
      },
      (e) => {
        e.GITHUB_REPOSITORY = 'suming1992/zashboard'
        e.CONFIRM_REPOSITORY = 'suming1992/zashboard'
      },
    )
    await preflightReject('confirm_repository mismatch', null, (e) => {
      e.CONFIRM_REPOSITORY = 'suming1992/other'
    })
    await preflightReject('wrong ref', null, (e) => {
      e.GITHUB_REF = 'refs/heads/dev'
    })
    await preflightReject('pull_request event', null, (e) => {
      e.GITHUB_EVENT_NAME = 'pull_request'
    })
    await preflightReject('confirm_sha mismatch', null, (e) => {
      e.CONFIRM_SHA = OTHER_SHA
    })
    await preflightReject('confirm_tag mismatch', null, (e) => {
      e.CONFIRM_TAG = 'v9.9.9'
    })
    await preflightReject('missing approval record', null, (e) => {
      delete e.APPROVAL_RECORD
    })
    await preflightReject('control char approval record', null, (e) => {
      e.APPROVAL_RECORD = 'owner\napproval'
    })
    await preflightReject('non-hex expected digest', null, (e) => {
      e.EXPECTED_DIST_SHA256 = 'ABC'
    })
    await preflightReject('empty verify_run_id', null, (e) => {
      e.VERIFY_RUN_ID = ''
    })
    await preflightReject('main moved before preflight', (s) => {
      s.mainSha = OTHER_SHA
    })
    await preflightReject(
      'tag already exists',
      (s) => {
        s.tags.set(s.tag, MAIN_SHA)
      },
      null,
      /already exists/,
    )
    await preflightReject(
      'release already exists for tag',
      (s) => {
        s.releases.push({ id: 1, tag_name: s.tag, draft: true })
      },
      null,
      /already exists/,
    )
    await preflightReject(
      'same-name workflow but wrong path',
      (s) => {
        s.run.path = '.github/workflows/other.yml'
        s.attempt.path = '.github/workflows/other.yml'
      },
      null,
      /workflow path/,
    )
    await preflightReject(
      'same-name workflow wrong workflow id',
      (s) => {
        s.workflow.id = 99999
      },
      null,
      /workflow identity id mismatch/,
    )
    await preflightReject(
      'workflow name mismatch',
      (s) => {
        s.run.name = 'Verify Other'
        s.attempt.name = 'Verify Other'
      },
      null,
      /workflow name/,
    )
    await preflightReject(
      'PR run event',
      (s) => {
        s.run.event = 'pull_request'
        s.attempt.event = 'pull_request'
      },
      null,
      /event must be workflow_dispatch/,
    )
    await preflightReject(
      'PR head branch',
      (s) => {
        s.run.head_branch = 'feature'
        s.attempt.head_branch = 'feature'
      },
      null,
      /head_branch/,
    )
    await preflightReject(
      'run not success',
      (s) => {
        s.run.conclusion = 'failure'
      },
      null,
      /conclusion must be success/,
    )
    await preflightReject(
      'rerun attempt differs from latest attempt',
      (s) => {
        s.run.run_attempt = 2
      },
      null,
      /run_attempt/,
    )
    await preflightReject(
      'attempt job failed',
      (s) => {
        s.jobs[0].conclusion = 'failure'
      },
      null,
      /attempt job failed/,
    )
    await preflightReject(
      'artifact name mismatch',
      (s) => {
        s.artifacts[0].name = 'other-dist'
        s.artifact.name = 'other-dist'
      },
      null,
      /expected exactly one artifact/,
    )
    await preflightReject(
      'multiple artifacts for run',
      (s) => {
        s.artifacts.push({ ...s.artifact, id: ARTIFACT_ID + 1 })
      },
      null,
      /expected exactly one artifact/,
    )
    await preflightReject(
      'artifact expired',
      (s) => {
        s.artifacts[0].expired = true
        s.artifact.expired = true
      },
      null,
      /expired/,
    )
    await preflightReject(
      'artifact-by-id digest metadata mismatch',
      (s) => {
        s.faults.artifactByIdDigestMismatch = true
      },
      null,
      /artifact-by-id digest mismatch/,
    )
    await preflightReject(
      'artifact created outside attempt window',
      (s) => {
        s.artifacts[0].created_at = '2027-01-01T00:00:00Z'
      },
      null,
      /outside locked attempt window/,
    )
    await preflightReject(
      'artifact outer digest mismatch with content',
      (s) => {
        s.artifacts[0].digest = `sha256:${'0'.repeat(64)}`
      },
      null,
      /artifact archive SHA-256 differs/,
    )
    await preflightReject(
      'expected nodekeep-dist.zip digest drift',
      null,
      (e) => {
        e.EXPECTED_DIST_SHA256 = '1'.repeat(64)
      },
      /independent expected digest/,
    )
    await preflightReject(
      'expected sha-file digest drift',
      null,
      (e) => {
        e.EXPECTED_SHA256_FILE_SHA256 = '2'.repeat(64)
      },
      /independent expected digest/,
    )
    await preflightReject(
      'expected build-info digest drift',
      null,
      (e) => {
        e.EXPECTED_BUILD_INFO_SHA256 = '3'.repeat(64)
      },
      /independent expected digest/,
    )
    await preflightReject(
      'release notes symlink mode',
      (s) => {
        for (const e of s.tree) if (e.path === 'docs/release-notes.md') e.mode = '120000'
      },
      null,
      /mode 100644/,
    )
    await preflightReject(
      'release notes untracked',
      (s) => {
        s.tree = s.tree.filter((e) => e.path !== 'docs/release-notes.md')
      },
      null,
      /release notes/,
    )
    await preflightReject(
      'release notes path is directory/symlink-like',
      (s) => {
        for (const e of s.tree)
          if (e.path === '.github/workflows/dashboard-local.yml') e.mode = '120000'
      },
      null,
      /mode 100644/,
    )
    await preflightReject(
      'outer artifact has extra entry',
      (s) => {
        const extra = makeZip([
          { name: 'nodekeep-dist.zip', data: s.innerZip },
          { name: 'nodekeep-dist.zip.sha256', data: s.shaFileBuf },
          { name: 'dist-build-info.txt', data: s.buildInfoBuf },
          { name: 'extra.txt', data: Buffer.from('x') },
        ])
        s.outerZip = extra
        s.artifacts[0].size_in_bytes = extra.length
        s.artifacts[0].digest = `sha256:${sha256(extra)}`
      },
      null,
      /artifact archive must contain exactly/,
    )
    await preflightReject(
      'build-info extra key',
      (s) => {
        const info = { ...s.buildInfoMap, unexpected: 'x' }
        s.buildInfoBuf = Buffer.from(
          Object.entries(info)
            .map(([k, v]) => `${k}=${v}`)
            .join('\n') + '\n',
        )
        s.outerZip = makeZip([
          { name: 'nodekeep-dist.zip', data: s.innerZip },
          { name: 'nodekeep-dist.zip.sha256', data: s.shaFileBuf },
          { name: 'dist-build-info.txt', data: s.buildInfoBuf },
        ])
        s.artifacts[0].size_in_bytes = s.outerZip.length
        s.artifacts[0].digest = `sha256:${sha256(s.outerZip)}`
        s.artifacts[0].name = `rust-dashboard-${MAIN_SHA}-${RUN_ATTEMPT}`
      },
      (e, f, s) => {
        e.EXPECTED_BUILD_INFO_SHA256 = sha256(s.buildInfoBuf)
      },
      /keys do not match/,
    )
    await preflightReject(
      'build-info distributable false',
      (s) => {
        const info = { ...s.buildInfoMap, distributable: 'false' }
        s.buildInfoBuf = Buffer.from(
          Object.entries(info)
            .map(([k, v]) => `${k}=${v}`)
            .join('\n') + '\n',
        )
        s.outerZip = makeZip([
          { name: 'nodekeep-dist.zip', data: s.innerZip },
          { name: 'nodekeep-dist.zip.sha256', data: s.shaFileBuf },
          { name: 'dist-build-info.txt', data: s.buildInfoBuf },
        ])
        s.artifacts[0].size_in_bytes = s.outerZip.length
        s.artifacts[0].digest = `sha256:${sha256(s.outerZip)}`
      },
      (e, f, s) => {
        e.EXPECTED_BUILD_INFO_SHA256 = sha256(s.buildInfoBuf)
      },
      /distributable must be true/,
    )
    await preflightReject(
      'sha256 file with two entries',
      (s) => {
        s.shaFileBuf = Buffer.from(
          `${s.buildInfoMap.dist_zip_sha256}  nodekeep-dist.zip\n${'0'.repeat(64)}  other.zip\n`,
        )
        s.outerZip = makeZip([
          { name: 'nodekeep-dist.zip', data: s.innerZip },
          { name: 'nodekeep-dist.zip.sha256', data: s.shaFileBuf },
          { name: 'dist-build-info.txt', data: s.buildInfoBuf },
        ])
        s.artifacts[0].size_in_bytes = s.outerZip.length
        s.artifacts[0].digest = `sha256:${sha256(s.outerZip)}`
      },
      (e, f, s) => {
        e.EXPECTED_SHA256_FILE_SHA256 = sha256(s.shaFileBuf)
      },
      /sha256 file must be exactly one line/,
    )
    await preflightReject(
      'outer artifact zip bad JSON metadata',
      (s) => {
        s.outerZip = Buffer.from('not a zip')
        s.artifacts[0].size_in_bytes = s.outerZip.length
        s.artifacts[0].digest = `sha256:${sha256(s.outerZip)}`
      },
      (e) => {
        e.EXPECTED_DIST_SHA256 = '4'.repeat(64)
      },
    )

    // Release notes control-char check against a temp repo is covered by archive tests; verify fixed notes selected, no arbitrary file input via CLI:
    await expectRejects('CLI rejects arbitrary notes args', () =>
      runCli(['publish', '--notes-file', 'README.md'], {
        ...process.env,
        NK_OFFLINE_SELFTEST: '1',
      }),
    )
    await expectRejects('offline CLI requires NK_OFFLINE_SELFTEST=1', () =>
      runCli(['preflight', '--offline-api-base', 'http://127.0.0.1:1', '--offline-selftest'], {
        ...process.env,
        GITHUB_REPOSITORY: TARGET_REPOSITORY,
        NK_OFFLINE_SELFTEST: '',
      }),
    )
    await expectRejects('offline CLI requires --offline-selftest flag', () =>
      runCli(['preflight', '--offline-api-base', 'http://127.0.0.1:1'], {
        ...process.env,
        NK_OFFLINE_SELFTEST: '1',
      }),
    )

    // Publish rejection/interruption helpers
    const expectPublishReject = async (name, opts) => {
      await withServer(makeFixture(REPO_ROOT), async (apiBase, state) => {
        if (opts.beforePreflight) await opts.beforePreflight(state, apiBase)
        const env = baseEnv(state, apiBase, tmp)
        const logs = []
        const io = { log: (...a) => logs.push(a.join(' ')) }
        await runPreflight({
          env,
          repoRoot: REPO_ROOT,
          io,
          apiBase,
          offlineTest: true,
          allowedUploadOrigin: state.uploadBaseUrl,
        })
        const outputs = readOutputs(env.GITHUB_OUTPUT)
        const baseMut = mutating(state).length
        if (opts.afterPreflight) await opts.afterPreflight(state, apiBase)
        const pubEnv = makePublishEnv(env, outputs, {
          GITHUB_STEP_SUMMARY: join(tmp, `rej-${Math.random().toString(36).slice(2)}.md`),
        })
        if (opts.pubEnvMutate) opts.pubEnvMutate(pubEnv, outputs, state, pubEnv.GITHUB_STEP_SUMMARY)
        const releasesSnapshot = JSON.stringify(state.releases)
        const tagsSnapshot = JSON.stringify([...state.tags])
        await expectRejects(
          `publish rejected: ${name}`,
          () =>
            runPublish({
              env: pubEnv,
              repoRoot: REPO_ROOT,
              io,
              apiBase,
              offlineTest: true,
              allowedUploadOrigin: state.uploadBaseUrl,
            }),
          opts.pattern,
        )
        if (opts.expectNoWrite !== false)
          assert.equal(
            mutating(state).length,
            baseMut,
            `${name}: publish must not write after rejection`,
          )
        assert.equal(
          JSON.stringify(state.releases),
          releasesSnapshot,
          `${name}: release state must not change after rejection`,
        )
        assert.equal(
          JSON.stringify([...state.tags]),
          tagsSnapshot,
          `${name}: tag state must not change after rejection`,
        )
        assertNoSecrets(logs, [])
      })
    }

    for (const [fault, pattern] of [
      ['missingPrevious', /missing previous release v3\.32\.5/],
      ['replaceArtifactAtApproval', /source changed before first write/],
    ]) {
      await expectPublishReject(fault, {
        afterPreflight: (s) => {
          s.faults[fault] = true
        },
        pattern,
      })
    }
    for (const approval of [
      { reviewed: false },
      { approved: false },
      { reviewer: 'owner' },
      { owner: 'caller' },
      { digest: 'stale' },
    ]) {
      await expectPublishReject(`approval rejected ${JSON.stringify(approval)}`, {
        afterPreflight: (s) => {
          s.faults.approval = approval
        },
        pattern: /independent approval/,
      })
    }
    for (const [fault, pattern] of [
      ['badPublic', /anonymous download mismatch/],
      ['lostOld', /previous release changed/],
    ]) {
      await withServer(makeFixture(REPO_ROOT), async (apiBase, state) => {
        const env = baseEnv(state, apiBase, tmp)
        const opts = {
          apiBase,
          offlineTest: true,
          allowedUploadOrigin: state.uploadBaseUrl,
          io: {},
        }
        await runPreflight({ ...opts, env })
        state.faults[fault] = true
        await expectRejects(
          `post-publication alert for ${fault}`,
          () => runPublish({ ...opts, env: makePublishEnv(env, readOutputs(env.GITHUB_OUTPUT)) }),
          pattern,
        )
        assert.equal(state.releases[0].draft, false)
        assert.deepEqual(
          mutating(state).map((r) => r.method),
          ['POST', 'POST', 'PATCH'],
        )
      })
    }
    await expectPublishReject('main moved after preflight before first write', {
      afterPreflight: (s) => {
        s.mainSha = OTHER_SHA
      },
      pattern: /main SHA is|main moved|differs from locked main SHA/,
    })
    await expectPublishReject('rerun attempt changed after preflight', {
      afterPreflight: (s) => {
        s.run.run_attempt = 2
        s.attempt.run_attempt = 2
      },
      pattern: /run_attempt/,
    })
    await expectPublishReject('artifact ID changed after preflight', {
      afterPreflight: (s) => {
        s.artifact.id = ARTIFACT_ID + 100
        s.artifacts[0].id = ARTIFACT_ID + 100
      },
      pattern: /artifact ID differs|expected exactly one artifact/,
    })
    await expectPublishReject('artifact content/digest drift after preflight', {
      afterPreflight: (s) => {
        const extra = makeZip([
          { name: 'nodekeep-dist.zip', data: s.innerZip },
          { name: 'nodekeep-dist.zip.sha256', data: s.shaFileBuf },
          { name: 'dist-build-info.txt', data: s.buildInfoBuf },
          { name: 'extra.txt', data: Buffer.from('x') },
        ])
        s.outerZip = extra
        s.artifacts[0].size_in_bytes = extra.length
        s.artifacts[0].digest = `sha256:${sha256(extra)}`
      },
      pattern: /artifact outer digest differs|artifact archive|artifact size differs/,
    })
    await expectPublishReject('missing locked preflight output', {
      pubEnvMutate: (env) => {
        delete env.LOCKED_VERIFY_ARTIFACT_ID
      },
      pattern: /missing locked preflight output/,
    })
    await expectPublishReject('null/empty locked preflight output', {
      pubEnvMutate: (env) => {
        env.LOCKED_APPROVAL_RECORD = ''
      },
      pattern: /missing locked preflight output/,
    })
    await expectPublishReject('tampered locked expected digest', {
      pubEnvMutate: (env) => {
        env.LOCKED_EXPECTED_DIST_SHA256 = env.EXPECTED_DIST_SHA256 = '5'.repeat(64)
      },
      pattern:
        /SHA-256 differs from independent expected digest|locked expected dist digest mismatch/,
    })
    await expectPublishReject('existing tag wrong target', {
      afterPreflight: (s) => {
        s.tags.set(s.tag, OTHER_SHA)
      },
      pattern: /existing tag .* points to/,
    })
    await expectPublishReject('existing published release conflict', {
      afterPreflight: (s) => {
        s.tags.set(s.tag, MAIN_SHA)
        s.releases.push({
          id: 123,
          tag_name: s.tag,
          target_commitish: MAIN_SHA,
          name: `NodeKeep ${s.tag}`,
          body: s.notesBuf.toString('utf8'),
          draft: false,
          prerelease: false,
          published_at: '2026-12-16T09:00:00Z',
          html_url: `https://github.com/${s.repo}/releases/tag/${s.tag}`,
          assets: [],
        })
      },
      pattern: /asset count mismatch|multiple releases/,
    })
    await expectPublishReject('multiple drafts for tag', {
      afterPreflight: (s) => {
        s.tags.set(s.tag, MAIN_SHA)
        for (const id of [201, 202])
          s.releases.push({
            id,
            tag_name: s.tag,
            target_commitish: MAIN_SHA,
            name: `NodeKeep ${s.tag}`,
            body: s.notesBuf.toString('utf8'),
            draft: true,
            prerelease: false,
            published_at: null,
            html_url: `https://github.com/${s.repo}/releases/tag/untagged-${id}`,
            assets: [],
          })
      },
      pattern: /multiple releases/,
    })
    await expectPublishReject('draft exists without tag ref', {
      afterPreflight: (s) => {
        s.releases.push({
          id: 301,
          tag_name: s.tag,
          target_commitish: MAIN_SHA,
          name: `NodeKeep ${s.tag}`,
          body: s.notesBuf.toString('utf8'),
          draft: true,
          prerelease: false,
          published_at: null,
          html_url: `https://github.com/${s.repo}/releases/tag/untagged-301`,
          assets: [],
        })
      },
      pattern: /without a matching tag ref/,
    })
    await expectPublishReject('existing draft with mismatched asset', {
      afterPreflight: (s) => {
        s.tags.set(s.tag, MAIN_SHA)
        s.releases.push({
          id: 302,
          tag_name: s.tag,
          target_commitish: MAIN_SHA,
          name: `NodeKeep ${s.tag}`,
          body: s.notesBuf.toString('utf8'),
          draft: true,
          prerelease: false,
          published_at: null,
          html_url: `https://github.com/${s.repo}/releases/tag/untagged-302`,
          assets: [
            {
              id: 1,
              name: 'nodekeep-dist.zip',
              size: 5,
              digest: `sha256:${'0'.repeat(64)}`,
              state: 'uploaded',
            },
          ],
        })
      },
      pattern: /size mismatch|digest mismatch/,
    })
    await expectPublishReject('existing draft with extra asset', {
      afterPreflight: (s) => {
        s.tags.set(s.tag, MAIN_SHA)
        s.releases.push({
          id: 303,
          tag_name: s.tag,
          target_commitish: MAIN_SHA,
          name: `NodeKeep ${s.tag}`,
          body: s.notesBuf.toString('utf8'),
          draft: true,
          prerelease: false,
          published_at: null,
          html_url: `https://github.com/${s.repo}/releases/tag/untagged-303`,
          assets: [
            {
              id: 1,
              name: 'extra.txt',
              size: 1,
              digest: `sha256:${'0'.repeat(64)}`,
              state: 'uploaded',
            },
          ],
        })
      },
      pattern: /unexpected asset name/,
    })
    await expectPublishReject('existing draft with different notes body', {
      afterPreflight: (s) => {
        s.tags.set(s.tag, MAIN_SHA)
        s.releases.push({
          id: 304,
          tag_name: s.tag,
          target_commitish: MAIN_SHA,
          name: `NodeKeep ${s.tag}`,
          body: 'tampered notes',
          draft: true,
          prerelease: false,
          published_at: null,
          html_url: `https://github.com/${s.repo}/releases/tag/untagged-304`,
          assets: [],
        })
      },
      pattern: /release body differs/,
    })

    // Upload target: only the draft's validated upload_url on the separate upload host is used.
    // Wrong host/repo/release ID/path/scheme/missing template reject before any upload; no
    // credential ever reaches an unauthorized host, and the API host never receives uploads.
    {
      const badTargets = [
        [
          'wrong host',
          (s, id) => `${s.spyBaseUrl}/repos/${s.repo}/releases/${id}/assets{?name,label}`,
        ],
        [
          'wrong repo',
          (s, id) => `${s.uploadBaseUrl}/repos/suming1992/other/releases/${id}/assets{?name,label}`,
        ],
        [
          'wrong release id',
          (s, id) => `${s.uploadBaseUrl}/repos/${s.repo}/releases/${id + 1}/assets{?name,label}`,
        ],
        [
          'wrong path',
          (s, id) => `${s.uploadBaseUrl}/repos/${s.repo}/releases/${id}/assets-evil{?name,label}`,
        ],
        [
          'missing template suffix',
          (s, id) => `${s.uploadBaseUrl}/repos/${s.repo}/releases/${id}/assets`,
        ],
        [
          'wrong scheme',
          (s, id) =>
            `${s.uploadBaseUrl.replace('http://', 'https://')}/repos/${s.repo}/releases/${id}/assets{?name,label}`,
        ],
        ['missing upload_url', () => null],
        [
          'credentials in upload_url',
          (s, id) =>
            `${s.uploadBaseUrl.replace('http://', 'http://user:pass@')}/repos/${s.repo}/releases/${id}/assets{?name,label}`,
        ],
      ]
      for (const [name, buildUrl] of badTargets) {
        const fixture = makeFixture(REPO_ROOT)
        await withServer(fixture, async (apiBase, state) => {
          const env = baseEnv(fixture, apiBase, tmp)
          const logs = []
          const io = { log: (...a) => logs.push(a.join(' ')) }
          await runPreflight({
            env,
            repoRoot: REPO_ROOT,
            io,
            apiBase,
            offlineTest: true,
            allowedUploadOrigin: state.uploadBaseUrl,
          })
          const outputs = readOutputs(env.GITHUB_OUTPUT)
          const pubEnv = makePublishEnv(env, outputs, {
            GITHUB_STEP_SUMMARY: join(tmp, `bad-upload-url-${name.replace(/\W+/g, '-')}.md`),
          })
          state.faults.uploadUrlFor = (id) => buildUrl(state, id)
          await expectRejects(
            `upload target rejected: ${name}`,
            () =>
              runPublish({
                env: pubEnv,
                repoRoot: REPO_ROOT,
                io,
                apiBase,
                offlineTest: true,
                allowedUploadOrigin: state.uploadBaseUrl,
              }),
            /upload_url|upload origin|upload/,
          )
          assert.equal(
            state.apiAssetUploadAttempts,
            0,
            `${name}: API host upload attempt forbidden`,
          )
          assert.equal(state.uploadRequests.length, 0, `${name}: no upload request to upload host`)
          assert.equal(
            state.spyRequests.length,
            0,
            `${name}: unauthorized host must not be contacted`,
          )
          assert.equal(
            state.requests.filter((r) => r.method === 'PATCH').length,
            0,
            `${name}: no PATCH`,
          )
          assert.equal(state.uploads.length, 0, `${name}: no asset stored`)
          assertNoSecrets(logs, [])
        })
      }
      // Draft creation and first by-ID read have a valid upload_url; only the fresh read right
      // before the first upload returns a wrong target -> reject before any upload request.
      {
        const fixture = makeFixture(REPO_ROOT)
        await withServer(fixture, async (apiBase, state) => {
          const env = baseEnv(fixture, apiBase, tmp)
          const logs = []
          const io = { log: (...a) => logs.push(a.join(' ')) }
          await runPreflight({
            env,
            repoRoot: REPO_ROOT,
            io,
            apiBase,
            offlineTest: true,
            allowedUploadOrigin: state.uploadBaseUrl,
          })
          const outputs = readOutputs(env.GITHUB_OUTPUT)
          const pubEnv = makePublishEnv(env, outputs, {
            GITHUB_STEP_SUMMARY: join(tmp, 'fresh-read-bad-upload-url.md'),
          })
          state.faults.uploadUrlOnByIdRead = {
            skip: 1,
            url: (id) =>
              `${state.spyBaseUrl}/repos/${state.repo}/releases/${id}/assets{?name,label}`,
          }
          await expectRejects(
            'upload target rejected: fresh pre-upload by-ID read wrong host',
            () =>
              runPublish({
                env: pubEnv,
                repoRoot: REPO_ROOT,
                io,
                apiBase,
                offlineTest: true,
                allowedUploadOrigin: state.uploadBaseUrl,
              }),
            /upload_url|upload origin|upload/,
          )
          assert.equal(state.uploadRequests.length, 0)
          assert.equal(state.spyRequests.length, 0)
          assert.equal(state.requests.filter((r) => r.method === 'PATCH').length, 0)
          assert.equal(state.apiAssetUploadAttempts, 0)
          assertNoSecrets(logs, [])
        })
      }
      // Redirect response from the upload host: reject, do not follow, never forward credentials.
      {
        const fixture = makeFixture(REPO_ROOT)
        await withServer(fixture, async (apiBase, state) => {
          const env = baseEnv(fixture, apiBase, tmp)
          const logs = []
          const io = { log: (...a) => logs.push(a.join(' ')) }
          await runPreflight({
            env,
            repoRoot: REPO_ROOT,
            io,
            apiBase,
            offlineTest: true,
            allowedUploadOrigin: state.uploadBaseUrl,
          })
          const outputs = readOutputs(env.GITHUB_OUTPUT)
          const pubEnv = makePublishEnv(env, outputs, {
            GITHUB_STEP_SUMMARY: join(tmp, 'upload-redirect.md'),
          })
          state.faults.uploadRedirect = {
            'nodekeep-dist.zip': `${state.spyBaseUrl}/steal?token=${SIGNED_QUERY_SECRET}`,
          }
          await expectRejects(
            'upload target rejected: redirect from upload host is not followed',
            () =>
              runPublish({
                env: pubEnv,
                repoRoot: REPO_ROOT,
                io,
                apiBase,
                offlineTest: true,
                allowedUploadOrigin: state.uploadBaseUrl,
              }),
            /redirect; refusing to follow or forward credentials/,
          )
          assert.equal(state.uploadRequests.length, 1, 'redirect must not be retried/followed')
          assert.equal(state.uploadRequests[0].assetNameQuery, 'nodekeep-dist.zip')
          assert.equal(
            state.spyRequests.length,
            0,
            'redirect target must receive no request/credentials',
          )
          assert.equal(state.requests.filter((r) => r.method === 'PATCH').length, 0)
          assert.equal(state.uploads.length, 0)
          assert.equal(state.apiAssetUploadAttempts, 0)
          assertNoSecrets(logs, [summaryText(pubEnv)])
        })
      }
    }

    for (const faultName of ['null-id', 'missing-id']) {
      const fixture = makeFixture(REPO_ROOT)
      await withServer(fixture, async (apiBase, state) => {
        state.faults.releaseCreate = faultName
        const env = baseEnv(fixture, apiBase, tmp)
        const logs = []
        const io = { log: (...a) => logs.push(a.join(' ')) }
        await runPreflight({
          env,
          repoRoot: REPO_ROOT,
          io,
          apiBase,
          offlineTest: true,
          allowedUploadOrigin: state.uploadBaseUrl,
        })
        const outputs = readOutputs(env.GITHUB_OUTPUT)
        const pubEnv = makePublishEnv(env, outputs, {
          GITHUB_STEP_SUMMARY: join(tmp, `nullid-${faultName}.md`),
        })
        // Re-preflight in this fixture passed before fault set? fault only affects POST create; preflight read-only passes.
        await expectRejects(
          `publish rejected: draft response ${faultName}`,
          () =>
            runPublish({
              env: pubEnv,
              repoRoot: REPO_ROOT,
              io,
              apiBase,
              offlineTest: true,
              allowedUploadOrigin: state.uploadBaseUrl,
            }),
          /unique integer id|id missing|missing a valid/,
        )
        assert.equal(
          state.tags.get(fixture.tag),
          MAIN_SHA,
          'tag was created before draft response was rejected',
        )
        assert.equal(state.releases.length, 0, 'no draft stored when ID response invalid')
        assert.equal(state.uploads.length, 0, 'no asset upload after invalid draft ID')
        assert.equal(
          state.requests.filter((r) => r.method === 'PATCH').length,
          0,
          'no publish PATCH after invalid draft ID',
        )
        assert.deepEqual(
          mutating(state).map((r) => r.method),
          ['POST', 'POST'],
          'only tag creation and the invalid draft-create response happened before rejection',
        )
        state.faults.releaseCreate = null
        const writes = mutating(state).length
        const uploads = state.uploadRequests.length
        await assert.rejects(
          runPublish({
            env: pubEnv,
            repoRoot: REPO_ROOT,
            io,
            apiBase,
            offlineTest: true,
            allowedUploadOrigin: state.uploadBaseUrl,
          }),
          /existing tag or release/,
        )
        assert.equal(mutating(state).length, writes)
        assert.equal(state.uploadRequests.length, uploads)
        check('interrupted publication cannot resume, scenario 1')
      })
    }

    {
      const fixture = makeFixture(REPO_ROOT)
      await withServer(fixture, async (apiBase, state) => {
        const env = baseEnv(fixture, apiBase, tmp)
        const logs = []
        const io = { log: (...a) => logs.push(a.join(' ')) }
        await runPreflight({
          env,
          repoRoot: REPO_ROOT,
          io,
          apiBase,
          offlineTest: true,
          allowedUploadOrigin: state.uploadBaseUrl,
        })
        const outputs = readOutputs(env.GITHUB_OUTPUT)
        const pubEnv = makePublishEnv(env, outputs, {
          GITHUB_STEP_SUMMARY: join(tmp, 'interrupt-upload.md'),
        })
        state.faults.upload = { 'nodekeep-dist.zip': 'fail-after-store' }
        await expectRejects(
          'publish interruption after first asset stored',
          () =>
            runPublish({
              env: pubEnv,
              repoRoot: REPO_ROOT,
              io,
              apiBase,
              offlineTest: true,
              allowedUploadOrigin: state.uploadBaseUrl,
            }),
          /request failed|HTTP 500|fetch failed|socket|aborted|terminated/i,
        )
        assert.equal(state.tags.get(fixture.tag), MAIN_SHA)
        assert.equal(state.releases.length, 1)
        assert.equal(state.releases[0].draft, true)
        assert.equal(
          state.releases[0].assets.length,
          1,
          'nodekeep-dist.zip stored once before interruption',
        )
        assert.equal(state.latestId, null)
        state.faults.upload = null
        const uploadsBefore = state.uploads.filter((u) => u.name === 'nodekeep-dist.zip').length
        const writes = mutating(state).length
        const uploads = state.uploadRequests.length
        await assert.rejects(
          runPublish({
            env: pubEnv,
            repoRoot: REPO_ROOT,
            io,
            apiBase,
            offlineTest: true,
            allowedUploadOrigin: state.uploadBaseUrl,
          }),
          /existing tag or release/,
        )
        assert.equal(mutating(state).length, writes)
        assert.equal(state.uploadRequests.length, uploads)
        check('interrupted publication cannot resume, scenario 2')
      })
    }

    {
      const fixture = makeFixture(REPO_ROOT)
      await withServer(fixture, async (apiBase, state) => {
        const env = baseEnv(fixture, apiBase, tmp)
        const logs = []
        const io = { log: (...a) => logs.push(a.join(' ')) }
        await runPreflight({
          env,
          repoRoot: REPO_ROOT,
          io,
          apiBase,
          offlineTest: true,
          allowedUploadOrigin: state.uploadBaseUrl,
        })
        const outputs = readOutputs(env.GITHUB_OUTPUT)
        const pubEnv = makePublishEnv(env, outputs, {
          GITHUB_STEP_SUMMARY: join(tmp, 'interrupt-draft.md'),
        })
        state.faults.upload = { 'nodekeep-dist.zip': 'fail-before-store' }
        await expectRejects(
          'publish interruption after draft before assets',
          () =>
            runPublish({
              env: pubEnv,
              repoRoot: REPO_ROOT,
              io,
              apiBase,
              offlineTest: true,
              allowedUploadOrigin: state.uploadBaseUrl,
            }),
          /HTTP 500|failed/,
        )
        assert.equal(state.releases.length, 1)
        assert.equal(state.releases[0].draft, true)
        assert.equal(state.releases[0].assets.length, 0)
        assert.equal(state.uploads.length, 0)
        state.faults.upload = null
        const writes = mutating(state).length
        const uploads = state.uploadRequests.length
        await assert.rejects(
          runPublish({
            env: pubEnv,
            repoRoot: REPO_ROOT,
            io,
            apiBase,
            offlineTest: true,
            allowedUploadOrigin: state.uploadBaseUrl,
          }),
          /existing tag or release/,
        )
        assert.equal(mutating(state).length, writes)
        assert.equal(state.uploadRequests.length, uploads)
        check('interrupted publication cannot resume, scenario 3')
      })
    }

    {
      const fixture = makeFixture(REPO_ROOT)
      await withServer(fixture, async (apiBase, state) => {
        const env = baseEnv(fixture, apiBase, tmp)
        const logs = []
        const io = { log: (...a) => logs.push(a.join(' ')) }
        await runPreflight({
          env,
          repoRoot: REPO_ROOT,
          io,
          apiBase,
          offlineTest: true,
          allowedUploadOrigin: state.uploadBaseUrl,
        })
        const outputs = readOutputs(env.GITHUB_OUTPUT)
        const pubEnv = makePublishEnv(env, outputs, {
          GITHUB_STEP_SUMMARY: join(tmp, 'interrupt-patch.md'),
        })
        state.faults.patch = 'fail-after-apply'
        await expectRejects(
          'publish interruption after PATCH applied',
          () =>
            runPublish({
              env: pubEnv,
              repoRoot: REPO_ROOT,
              io,
              apiBase,
              offlineTest: true,
              allowedUploadOrigin: state.uploadBaseUrl,
            }),
          /request failed|failed|socket/i,
        )
        assert.equal(state.releases.length, 1)
        assert.equal(state.releases[0].draft, false, 'PATCH applied on server')
        assert.equal(state.releases[0].assets.length, 3)
        const mutBefore = mutating(state).length
        state.faults.patch = null
        const writes = mutating(state).length
        const uploads = state.uploadRequests.length
        await assert.rejects(
          runPublish({
            env: pubEnv,
            repoRoot: REPO_ROOT,
            io,
            apiBase,
            offlineTest: true,
            allowedUploadOrigin: state.uploadBaseUrl,
          }),
          /existing tag or release/,
        )
        assert.equal(mutating(state).length, writes)
        assert.equal(state.uploadRequests.length, uploads)
        check('interrupted publication cannot resume, scenario 4')
      })
    }

    {
      const fixture = makeFixture(REPO_ROOT)
      await withServer(fixture, async (apiBase, state) => {
        const env = baseEnv(fixture, apiBase, tmp)
        const logs = []
        const io = { log: (...a) => logs.push(a.join(' ')) }
        await runPreflight({
          env,
          repoRoot: REPO_ROOT,
          io,
          apiBase,
          offlineTest: true,
          allowedUploadOrigin: state.uploadBaseUrl,
        })
        const outputs = readOutputs(env.GITHUB_OUTPUT)
        const pubEnv = makePublishEnv(env, outputs, {
          GITHUB_STEP_SUMMARY: join(tmp, 'interrupt-patch-before.md'),
        })
        state.faults.patch = 'fail-before'
        await expectRejects(
          'publish PATCH fails before apply',
          () =>
            runPublish({
              env: pubEnv,
              repoRoot: REPO_ROOT,
              io,
              apiBase,
              offlineTest: true,
              allowedUploadOrigin: state.uploadBaseUrl,
            }),
          /HTTP 500/,
        )
        assert.equal(state.releases.length, 1)
        assert.equal(state.releases[0].draft, true)
        assert.equal(state.releases[0].assets.length, 3)
        state.faults.patch = null
        const uploadsBefore = state.uploads.length
        const writes = mutating(state).length
        const uploads = state.uploadRequests.length
        await assert.rejects(
          runPublish({
            env: pubEnv,
            repoRoot: REPO_ROOT,
            io,
            apiBase,
            offlineTest: true,
            allowedUploadOrigin: state.uploadBaseUrl,
          }),
          /existing tag or release/,
        )
        assert.equal(mutating(state).length, writes)
        assert.equal(state.uploadRequests.length, uploads)
        check('interrupted publication cannot resume, scenario 5')
      })
    }

    // Conflict: draft creation 422 after preflight -> fail closed, no assets/publish.
    {
      const fixture = makeFixture(REPO_ROOT)
      await withServer(fixture, async (apiBase, state) => {
        const env = baseEnv(fixture, apiBase, tmp)
        const logs = []
        const io = { log: (...a) => logs.push(a.join(' ')) }
        await runPreflight({
          env,
          repoRoot: REPO_ROOT,
          io,
          apiBase,
          offlineTest: true,
          allowedUploadOrigin: state.uploadBaseUrl,
        })
        const outputs = readOutputs(env.GITHUB_OUTPUT)
        const pubEnv = makePublishEnv(env, outputs, {
          GITHUB_STEP_SUMMARY: join(tmp, 'conflict-draft.md'),
        })
        state.faults.releaseCreate = 'conflict-422'
        await expectRejects(
          'draft create conflict 422',
          () =>
            runPublish({
              env: pubEnv,
              repoRoot: REPO_ROOT,
              io,
              apiBase,
              offlineTest: true,
              allowedUploadOrigin: state.uploadBaseUrl,
            }),
          /HTTP 422/,
        )
        assert.equal(state.releases.length, 0)
        assert.equal(state.uploads.length, 0)
        assert.equal(state.requests.filter((r) => r.method === 'PATCH').length, 0)
        assert.equal(state.tags.get(fixture.tag), MAIN_SHA)
        check(
          'draft creation conflict (422) fails closed: no assets uploaded, no publish, no overwrite',
        )
      })
    }

    // Conflict: asset upload returns wrong digest -> fail closed, no publish.
    {
      const fixture = makeFixture(REPO_ROOT)
      await withServer(fixture, async (apiBase, state) => {
        const env = baseEnv(fixture, apiBase, tmp)
        const logs = []
        const io = { log: (...a) => logs.push(a.join(' ')) }
        await runPreflight({
          env,
          repoRoot: REPO_ROOT,
          io,
          apiBase,
          offlineTest: true,
          allowedUploadOrigin: state.uploadBaseUrl,
        })
        const outputs = readOutputs(env.GITHUB_OUTPUT)
        const pubEnv = makePublishEnv(env, outputs, {
          GITHUB_STEP_SUMMARY: join(tmp, 'wrong-digest.md'),
        })
        state.faults.upload = { 'nodekeep-dist.zip.sha256': 'wrong-digest' }
        await expectRejects(
          'asset upload response digest mismatch',
          () =>
            runPublish({
              env: pubEnv,
              repoRoot: REPO_ROOT,
              io,
              apiBase,
              offlineTest: true,
              allowedUploadOrigin: state.uploadBaseUrl,
            }),
          /digest mismatch/,
        )
        assert.equal(state.releases.length, 1)
        assert.equal(state.releases[0].draft, true)
        assert.equal(state.requests.filter((r) => r.method === 'PATCH').length, 0)
        assert.equal(state.latestId, null)
        check('asset upload digest mismatch fails closed before publish')
      })
    }

    // Main moves after assets but before PATCH: leave draft unpublished, no PATCH.
    {
      const fixture = makeFixture(REPO_ROOT)
      await withServer(fixture, async (apiBase, state) => {
        const env = baseEnv(fixture, apiBase, tmp)
        const logs = []
        const io = { log: (...a) => logs.push(a.join(' ')) }
        await runPreflight({
          env,
          repoRoot: REPO_ROOT,
          io,
          apiBase,
          offlineTest: true,
          allowedUploadOrigin: state.uploadBaseUrl,
        })
        const outputs = readOutputs(env.GITHUB_OUTPUT)
        const pubEnv = makePublishEnv(env, outputs, {
          GITHUB_STEP_SUMMARY: join(tmp, 'main-move-late.md'),
        })
        const originalSha = state.mainSha
        Object.defineProperty(state, 'mainSha', {
          configurable: true,
          get() {
            return state.releases[0]?.assets?.length === 3 && state.releases[0]?.draft === true
              ? OTHER_SHA
              : originalSha
          },
          set(v) {
            Object.defineProperty(state, 'mainSha', {
              value: v,
              writable: true,
              configurable: true,
              enumerable: true,
            })
          },
        })
        await expectRejects(
          'main moved after assets before publish',
          () =>
            runPublish({
              env: pubEnv,
              repoRoot: REPO_ROOT,
              io,
              apiBase,
              offlineTest: true,
              allowedUploadOrigin: state.uploadBaseUrl,
            }),
          /main moved before publish/,
        )
        assert.equal(state.releases.length, 1)
        assert.equal(state.releases[0].draft, true)
        assert.equal(state.releases[0].assets.length, 3)
        assert.equal(state.requests.filter((r) => r.method === 'PATCH').length, 0)
        assert.equal(state.latestId, null)
        check(
          'main moved after asset upload aborts before publish PATCH, leaving draft unpublished',
        )
      })
    }

    // Final pre-PATCH re-read: drift that appears only on the last read must cause zero PATCH.
    {
      const driftCases = [
        ['release id', /release response id mismatch/, (rel) => (rel.id += 1)],
        ['title', /release title mismatch/, (rel) => (rel.name = 'drifted title')],
        ['body', /release body differs/, (rel) => (rel.body = 'drifted notes')],
        ['tag_name', /release tag_name mismatch/, (rel) => (rel.tag_name = 'v0.0.0')],
        ['target_commitish', /target_commitish/, (rel) => (rel.target_commitish = OTHER_SHA)],
        ['draft false', /no longer a draft/, (rel) => (rel.draft = false)],
        ['prerelease true', /no longer a draft/, (rel) => (rel.prerelease = true)],
        [
          'asset digest',
          /digest mismatch/,
          (rel) => (rel.assets[0].digest = `sha256:${'0'.repeat(64)}`),
        ],
        ['asset size', /size mismatch/, (rel) => (rel.assets[0].size += 1)],
        [
          'asset id',
          /pre-publish asset id changed|asset id changed/,
          (rel) => (rel.assets[0].id += 1),
        ],
        ['asset name', /unexpected asset name/, (rel) => (rel.assets[0].name = 'drifted.zip')],
        ['asset state', /state is not uploaded/, (rel) => (rel.assets[0].state = 'starter')],
        [
          'extra asset',
          /unexpected asset name|asset count mismatch/,
          (rel) =>
            rel.assets.push({
              id: 123456,
              name: 'extra.txt',
              size: 1,
              digest: `sha256:${'0'.repeat(64)}`,
              state: 'uploaded',
            }),
        ],
        ['missing asset', /asset count mismatch/, (rel) => rel.assets.pop()],
      ]
      for (const [name, pattern, applyDrift] of driftCases) {
        const fixture = makeFixture(REPO_ROOT)
        await withServer(fixture, async (apiBase, state) => {
          const env = baseEnv(fixture, apiBase, tmp)
          const logs = []
          const io = { log: (...a) => logs.push(a.join(' ')) }
          await runPreflight({
            env,
            repoRoot: REPO_ROOT,
            io,
            apiBase,
            offlineTest: true,
            allowedUploadOrigin: state.uploadBaseUrl,
          })
          const outputs = readOutputs(env.GITHUB_OUTPUT)
          const pubEnv = makePublishEnv(env, outputs, {
            GITHUB_STEP_SUMMARY: join(tmp, `drift-${name.replace(/\W+/g, '-')}.md`),
          })
          state.faults.prepublishDrift = {
            skip: 1,
            apply: (rel) => {
              applyDrift(rel)
              return rel
            },
          }
          await expectRejects(
            `final pre-PATCH re-read rejected: ${name} drift only on last read`,
            () =>
              runPublish({
                env: pubEnv,
                repoRoot: REPO_ROOT,
                io,
                apiBase,
                offlineTest: true,
                allowedUploadOrigin: state.uploadBaseUrl,
              }),
            pattern,
          )
          assert.equal(
            state.faults.prepublishDrift.applied,
            true,
            `${name}: drift must have occurred on the final read`,
          )
          assert.equal(
            state.requests.filter((r) => r.method === 'PATCH').length,
            0,
            `${name}: drift at final re-read must cause zero PATCH`,
          )
          assert.equal(state.releases.length, 1)
          assert.equal(state.releases[0].draft, true)
          assert.equal(state.releases[0].assets.length, 3)
          assert.equal(state.latestId, null)
          assertNoSecrets(logs, [summaryText(pubEnv)])
        })
      }
      // Tag target drift that appears only on the last tag read before PATCH.
      {
        const fixture = makeFixture(REPO_ROOT)
        await withServer(fixture, async (apiBase, state) => {
          const env = baseEnv(fixture, apiBase, tmp)
          const logs = []
          const io = { log: (...a) => logs.push(a.join(' ')) }
          await runPreflight({
            env,
            repoRoot: REPO_ROOT,
            io,
            apiBase,
            offlineTest: true,
            allowedUploadOrigin: state.uploadBaseUrl,
          })
          const outputs = readOutputs(env.GITHUB_OUTPUT)
          const pubEnv = makePublishEnv(env, outputs, {
            GITHUB_STEP_SUMMARY: join(tmp, 'drift-tag-target.md'),
          })
          state.faults.tagDrift = { skip: 1, sha: OTHER_SHA }
          await expectRejects(
            'final pre-PATCH re-read rejected: tag target drift only on last read',
            () =>
              runPublish({
                env: pubEnv,
                repoRoot: REPO_ROOT,
                io,
                apiBase,
                offlineTest: true,
                allowedUploadOrigin: state.uploadBaseUrl,
              }),
            /tag target changed before publish/,
          )
          assert.equal(state.requests.filter((r) => r.method === 'PATCH').length, 0)
          assert.equal(state.releases.length, 1)
          assert.equal(state.releases[0].draft, true)
          assert.equal(state.releases[0].assets.length, 3)
          assert.equal(state.latestId, null)
          assertNoSecrets(logs, [summaryText(pubEnv)])
        })
      }
      // Post-publish verification remains: freeze drift after PATCH is still detected (error, not success).
      // Asset ID drift immediately on the post-upload read is caught against upload responses too.
      {
        const fixture = makeFixture(REPO_ROOT)
        await withServer(fixture, async (apiBase, state) => {
          const env = baseEnv(fixture, apiBase, tmp)
          const logs = []
          const io = { log: (...a) => logs.push(a.join(' ')) }
          await runPreflight({
            env,
            repoRoot: REPO_ROOT,
            io,
            apiBase,
            offlineTest: true,
            allowedUploadOrigin: state.uploadBaseUrl,
          })
          const outputs = readOutputs(env.GITHUB_OUTPUT)
          const pubEnv = makePublishEnv(env, outputs, {
            GITHUB_STEP_SUMMARY: join(tmp, 'drift-post-upload-asset-id.md'),
          })
          state.faults.prepublishDrift = {
            skip: 0,
            apply: (rel) => {
              rel.assets[0].id += 1
              return rel
            },
          }
          await expectRejects(
            'post-upload read rejected: asset ID differs from upload response before PATCH',
            () =>
              runPublish({
                env: pubEnv,
                repoRoot: REPO_ROOT,
                io,
                apiBase,
                offlineTest: true,
                allowedUploadOrigin: state.uploadBaseUrl,
              }),
            /asset id changed between upload and post-upload read/,
          )
          assert.equal(state.requests.filter((r) => r.method === 'PATCH').length, 0)
          assert.equal(state.releases[0].draft, true)
          assertNoSecrets(logs, [summaryText(pubEnv)])
        })
      }
      // Post-publish verification remains: freeze drift after PATCH is still detected (error, not success).
      {
        const fixture = makeFixture(REPO_ROOT)
        await withServer(fixture, async (apiBase, state) => {
          const env = baseEnv(fixture, apiBase, tmp)
          const logs = []
          const io = { log: (...a) => logs.push(a.join(' ')) }
          await runPreflight({
            env,
            repoRoot: REPO_ROOT,
            io,
            apiBase,
            offlineTest: true,
            allowedUploadOrigin: state.uploadBaseUrl,
          })
          const outputs = readOutputs(env.GITHUB_OUTPUT)
          const pubEnv = makePublishEnv(env, outputs, {
            GITHUB_STEP_SUMMARY: join(tmp, 'post-publish-drift.md'),
          })
          state.faults.postPublishDrift = {
            apply: (rel) => {
              rel.assets[0].digest = `sha256:${'0'.repeat(64)}`
              return rel
            },
          }
          await expectRejects(
            'post-publish verification detects asset digest drift after PATCH',
            () =>
              runPublish({
                env: pubEnv,
                repoRoot: REPO_ROOT,
                io,
                apiBase,
                offlineTest: true,
                allowedUploadOrigin: state.uploadBaseUrl,
              }),
            /digest mismatch/,
          )
          assert.equal(
            state.requests.filter((r) => r.method === 'PATCH').length,
            1,
            'PATCH already applied before final post-publish read',
          )
          assert.equal(state.releases[0].draft, false)
          assert.equal(state.latestId, state.releases[0].id)
          assertNoSecrets(logs, [summaryText(pubEnv)])
        })
      }
    }

    // Whole workflow rerun (fresh preflight) after an interrupted publish must reject the
    // old tag/draft; publish retries are also forbidden.
    {
      // (a) Tag-only state after draft creation response lost/ID null.
      const fixture = makeFixture(REPO_ROOT)
      await withServer(fixture, async (apiBase, state) => {
        const env = baseEnv(fixture, apiBase, tmp)
        const logs = []
        const io = { log: (...a) => logs.push(a.join(' ')) }
        await runPreflight({
          env,
          repoRoot: REPO_ROOT,
          io,
          apiBase,
          offlineTest: true,
          allowedUploadOrigin: state.uploadBaseUrl,
        })
        const outputs = readOutputs(env.GITHUB_OUTPUT)
        const pubEnv = makePublishEnv(env, outputs, {
          GITHUB_STEP_SUMMARY: join(tmp, 'rerun-preflight-tagonly.md'),
        })
        state.faults.releaseCreate = 'null-id'
        await expectRejects(
          'publish interrupted leaving only tag',
          () =>
            runPublish({
              env: pubEnv,
              repoRoot: REPO_ROOT,
              io,
              apiBase,
              offlineTest: true,
              allowedUploadOrigin: state.uploadBaseUrl,
            }),
          /unique integer id|missing a valid/,
        )
        state.faults.releaseCreate = null
        assert.equal(state.tags.get(fixture.tag), MAIN_SHA)
        assert.equal(state.releases.length, 0)
        const writesBefore = mutating(state).length
        const rerunEnv = {
          ...env,
          GITHUB_OUTPUT: join(tmp, 'rerun-tagonly-out.txt'),
          GITHUB_STEP_SUMMARY: join(tmp, 'rerun-tagonly-summary.md'),
        }
        await expectRejects(
          'whole workflow rerun rejected with existing tag (new preflight refused)',
          () =>
            runPreflight({
              env: rerunEnv,
              repoRoot: REPO_ROOT,
              io,
              apiBase,
              offlineTest: true,
              allowedUploadOrigin: state.uploadBaseUrl,
            }),
          /already exists; refusing preflight/,
        )
        assert.equal(mutating(state).length, writesBefore, 'rejected full rerun must not write')
        assert.equal(state.releases.length, 0)
        assert.equal(state.uploads.length, 0)
        assertNoSecrets(logs, [summaryText(pubEnv)])
        check(
          'whole workflow rerun after tag-only interruption is rejected by new preflight (no resume)',
        )
      })
      // (b) Tag + draft state after upload failure before first asset store.
      const fixture2 = makeFixture(REPO_ROOT)
      await withServer(fixture2, async (apiBase, state) => {
        const env = baseEnv(fixture2, apiBase, tmp)
        const logs = []
        const io = { log: (...a) => logs.push(a.join(' ')) }
        await runPreflight({
          env,
          repoRoot: REPO_ROOT,
          io,
          apiBase,
          offlineTest: true,
          allowedUploadOrigin: state.uploadBaseUrl,
        })
        const outputs = readOutputs(env.GITHUB_OUTPUT)
        const pubEnv = makePublishEnv(env, outputs, {
          GITHUB_STEP_SUMMARY: join(tmp, 'rerun-preflight-draft.md'),
        })
        state.faults.upload = { 'nodekeep-dist.zip': 'fail-before-store' }
        await expectRejects(
          'publish interrupted with tag and draft',
          () =>
            runPublish({
              env: pubEnv,
              repoRoot: REPO_ROOT,
              io,
              apiBase,
              offlineTest: true,
              allowedUploadOrigin: state.uploadBaseUrl,
            }),
          /HTTP 500/,
        )
        state.faults.upload = null
        assert.equal(state.tags.get(fixture2.tag), MAIN_SHA)
        assert.equal(state.releases.length, 1)
        assert.equal(state.releases[0].draft, true)
        assert.equal(state.releases[0].assets.length, 0)
        const writesBefore = mutating(state).length
        const rerunEnv = {
          ...env,
          GITHUB_OUTPUT: join(tmp, 'rerun-draft-out.txt'),
          GITHUB_STEP_SUMMARY: join(tmp, 'rerun-draft-summary.md'),
        }
        await expectRejects(
          'whole workflow rerun rejected with existing tag/draft (new preflight refused)',
          () =>
            runPreflight({
              env: rerunEnv,
              repoRoot: REPO_ROOT,
              io,
              apiBase,
              offlineTest: true,
              allowedUploadOrigin: state.uploadBaseUrl,
            }),
          /already exists; refusing preflight/,
        )
        assert.equal(mutating(state).length, writesBefore, 'rejected full rerun must not write')
        assert.equal(state.releases.length, 1)
        assert.equal(state.releases[0].assets.length, 0)
        assertNoSecrets(logs, [summaryText(pubEnv)])
        check(
          'whole workflow rerun after tag+draft interruption is rejected by new preflight (no resume)',
        )
      })
    }

    // Publish input/env rejection cases (no writes)
    await expectPublishReject('publish missing approval input', {
      pubEnvMutate: (env) => {
        env.APPROVAL_RECORD = ''
      },
      pattern: /missing required input\/env APPROVAL_RECORD/,
    })
    await expectPublishReject('publish unrenamed repository input', {
      pubEnvMutate: (env) => {
        env.GITHUB_REPOSITORY = 'suming1992/zashboard'
        env.CONFIRM_REPOSITORY = 'suming1992/zashboard'
      },
      pattern:
        /repository must be suming1992\/nodekeep|confirm_repository must equal suming1992\/nodekeep/,
    })
    await expectPublishReject('publish wrong ref', {
      pubEnvMutate: (env) => {
        env.GITHUB_REF = 'refs/heads/dev'
      },
      pattern: /refs\/heads\/main only/,
    })

    // Local notes and tracked bytes agree, isolating the content checks.
    const notes = readFileSync(join(REPO_ROOT, 'docs/release-notes.md'), 'utf8')
    for (const [name, badNotes, pattern] of [
      ['control character', Buffer.from('# NodeKeep 3.32.0\n\nbad\x07control\n'), /control characters/],
      [
        'stale version',
        Buffer.from(notes.replaceAll('**NodeKeep v', '**NodeKeep old v')),
        /release notes version mismatch/,
      ],
    ]) {
      const badRepo = join(tmp, 'bad-notes-repo')
      mkdirSync(join(badRepo, 'docs'), { recursive: true })
      mkdirSync(join(badRepo, '.github', 'workflows'), { recursive: true })
      mkdirSync(join(badRepo, 'app-rust/b'), { recursive: true })
      for (const f of ['app-rust/b/version', 'app-rust/b/repository'])
        writeFileSync(join(badRepo, f), readFileSync(join(REPO_ROOT, f)))
      writeFileSync(
        join(badRepo, '.github/workflows/dashboard-local.yml'),
        readFileSync(join(REPO_ROOT, '.github/workflows/dashboard-local.yml')),
      )
      writeFileSync(join(badRepo, 'docs/release-notes.md'), badNotes)
      const fixture = makeFixture(REPO_ROOT)
      const oldNotes = fixture.tree.find((e) => e.path === 'docs/release-notes.md')
      fixture.blobs.delete(oldNotes.sha)
      oldNotes.sha = gitBlobSha1(badNotes)
      fixture.blobs.set(oldNotes.sha, badNotes)
      await withServer(fixture, async (apiBase, state) => {
        const env = baseEnv(fixture, apiBase, tmp)
        const logs = []
        await expectRejects(
          `preflight rejected: fixed release notes ${name}`,
          () =>
            runPreflight({
              env,
              repoRoot: badRepo,
              io: { log: (...a) => logs.push(a.join(' ')) },
              apiBase,
              offlineTest: true,
              allowedUploadOrigin: state.uploadBaseUrl,
            }),
          pattern,
        )
        assert.equal(mutating(state).length, 0)
        assertNoSecrets(logs, [])
      })
    }

    // Workflow wiring / static safety checks (in addition to the actual offline simulations above)
    {
      const releaseText = readFileSync(join(REPO_ROOT, '.github/workflows/release.yml'), 'utf8')
      const verifyText = readFileSync(join(REPO_ROOT, '.github/workflows/verify.yml'), 'utf8')
      assert(
        releaseWorkflow && verifyWorkflow,
        'release.yml and verify.yml must parse as real YAML',
      )
      const jobs = releaseWorkflow.jobs || {}
      assert.deepEqual(Object.keys(jobs).sort(), ['preflight', 'publish'])
      assert.deepEqual(
        Object.keys(jobs.preflight.outputs || {}).sort(),
        [...LOCKED_OUTPUT_KEYS].sort(),
      )
      for (const key of LOCKED_OUTPUT_KEYS) {
        assert.equal(
          String(jobs.preflight.outputs[key]).trim(),
          `\${{ steps.lock.outputs.${key} }}`,
          `preflight job output ${key} must map to steps.lock.outputs.${key}`,
        )
      }
      const preflightStep = findWorkflowStep(releaseWorkflow, 'preflight')
      const publishStep = findWorkflowStep(releaseWorkflow, 'publish')
      assert(preflightStep && preflightStep.id === 'lock')
      assert(publishStep)
      assert.deepEqual(
        Object.keys(preflightStep.env).sort(),
        ['GH_TOKEN', ...INPUT_ENV_KEYS].sort(),
      )
      assert.equal(String(preflightStep.env.GH_TOKEN).trim(), '\${{ github.token }}')
      for (const key of INPUT_ENV_KEYS) {
        const inputName = key.toLowerCase()
        assert.equal(
          String(preflightStep.env[key]).trim(),
          `\${{ inputs.${inputName} }}`,
          `preflight input ${key} mapping`,
        )
        assert.equal(
          String(publishStep.env[key]).trim(),
          `\${{ inputs.${inputName} }}`,
          `publish input ${key} mapping`,
        )
      }
      const expectedLockedEnvKeys = LOCKED_OUTPUT_KEYS.map((k) => `LOCKED_${k.toUpperCase()}`)
      assert.deepEqual(
        Object.keys(publishStep.env)
          .filter((k) => k.startsWith('LOCKED_'))
          .sort(),
        [...expectedLockedEnvKeys].sort(),
      )
      assert.deepEqual(
        Object.keys(publishStep.env).sort(),
        ['GH_TOKEN', ...INPUT_ENV_KEYS, ...expectedLockedEnvKeys].sort(),
      )
      for (const key of LOCKED_OUTPUT_KEYS) {
        const envKey = `LOCKED_${key.toUpperCase()}`
        assert.equal(
          String(publishStep.env[envKey]).trim(),
          `\${{ needs.preflight.outputs.${key} }}`,
          `publish env ${envKey} must consume needs.preflight.outputs.${key}`,
        )
      }
      assert.deepEqual(Object.keys(releaseWorkflow.on), ['workflow_dispatch'])
      assert.equal(
        jobs.preflight.if,
        "github.repository == 'suming1992/nodekeep' && github.ref == 'refs/heads/main'",
      )
      const rust = yaml.parse(
        readFileSync(join(REPO_ROOT, '.github/workflows/dashboard-local.yml'), 'utf8'),
      )
      const upload = rust.jobs.package.steps.find((step) =>
        step.uses?.startsWith('actions/upload-artifact@'),
      )
      assert.equal(upload.with.name, 'rust-dashboard-${{ github.sha }}-${{ github.run_attempt }}')
      assert.deepEqual(
        upload.with.path
          .trim()
          .split('\n')
          .map((x) => x.split('/').at(-1)),
        ARTIFACT_FILES,
      )
      assert.equal(jobs.publish.needs, 'preflight')
      assert.equal(jobs.preflight.environment, undefined)
      assert.equal(jobs.publish.environment, undefined)
      assert.equal(jobs.publish.needs, 'preflight')
      assert.deepEqual(jobs.preflight.permissions, { contents: 'read', actions: 'read' })
      assert.deepEqual(jobs.publish.permissions, { contents: 'read', actions: 'read' })
      assert.deepEqual(releaseWorkflow.permissions, {})
      assert.equal(jobs.publish['if'], false)
      for (const key of LOCKED_OUTPUT_KEYS) {
        assert(
          releaseText.includes(
            `LOCKED_${key.toUpperCase()}: \${{ needs.preflight.outputs.${key} }}`,
          ),
          `release.yml missing locked output mapping for ${key}`,
        )
      }
      for (const key of INPUT_ENV_KEYS) {
        const occurrences = releaseText.split(`${key}:`).length - 1
        assert(
          occurrences >= 2,
          `release.yml must pass ${key} to both preflight and publish jobs (found ${occurrences})`,
        )
      }
      assert(!releaseText.includes('environment:'))
      assert(releaseText.includes('contents: read') && releaseText.includes('actions: read'))
      assert(!releaseText.includes('contents: write'))
      assert(!/secrets\./.test(releaseText), 'release workflow must not reference secrets')
      assert(
        !/\bpnpm\b|\bnpm\b|run build|zip -/.test(releaseText),
        'release workflow must not rebuild',
      )
      assert(!releaseText.includes('--jq --arg'), 'invalid gh api --jq --arg must not exist')
      assert(
        !releaseText.includes('release_notes_file'),
        'release notes path must be fixed, not an input',
      )
      assert(releaseText.includes('node scripts/nk-release.mjs preflight'))
      assert(releaseText.includes('node scripts/nk-release.mjs publish'))
      assert(verifyText.includes('node scripts/nk-release-selftest.mjs'))
      const vueUpload = verifyWorkflow.jobs.verify.steps.find((step) =>
        step.uses?.startsWith('actions/upload-artifact@'),
      )
      assert.equal(vueUpload.with.name, 'vue-verification-${{ github.sha }}')
      assert.deepEqual(vueUpload.with.path.trim().split('\n'), [
        'dist.zip',
        'dist.zip.sha256',
        'dist-build-info.txt',
      ])
      assert(
        verifyText.includes(
          '"${GITHUB_REF}" = "refs/heads/main" ]; then\n            DISTRIBUTABLE=false',
        ),
      )
      assert(
        verifyText.includes(
          'node scripts/nk-archive-verify.mjs verify-dist --zip dist.zip --sha256-file dist.zip.sha256 --expected-dir dist --license LICENSE --notices public/THIRD_PARTY_NOTICES.md --print-manifest-sha',
        ),
      )
      assert(
        verifyText.includes('third_party_notices_sha256=') &&
          verifyText.includes('dist_manifest_sha256='),
      )
      assert(
        !/unzip -q|unzip -Z1/.test(verifyText),
        'verify workflow must validate archive before extraction via validator script',
      )
      assert(verifyText.includes('node test/m3-compat.mjs --dist dist --update nodekeep'))
      assert(verifyText.includes('node test/m3-compat.mjs --update disabled'))
      assert(verifyText.includes('node test/m3-compat.mjs --update nodekeep'))
      assert(verifyText.includes('verify-update-disabled'))
      assert(verifyText.includes('VITE_NODEKEEP_UPDATE: nodekeep'))
      assert(verifyText.includes("VITE_NODEKEEP_UPDATE: ''"))
      assert(verifyText.includes('node test/m3-compat.mjs --dist dist --update disabled'))
      check(
        'workflow wiring/static safety: real YAML parsed 29 step->job->publish outputs & inputs mapped, publication disabled, no environment, read-only permissions, no rebuild/PAT, fixed notes, archive validator before extraction, four m3-compat update modes',
      )
    }
  } finally {
    rmSync(tmp, { recursive: true, force: true })
  }
}

async function main() {
  await runArchiveTests()
  await runReleaseTests()
  if (failures.length) {
    console.error(failures.join('\n'))
    process.exitCode = 1
  } else {
    console.log(`PASS ${pass}/${pass}`)
  }
}

main().catch((e) => {
  console.error('SELFTEST FAILED:', e instanceof Error ? e.stack : e)
  process.exitCode = 1
})
