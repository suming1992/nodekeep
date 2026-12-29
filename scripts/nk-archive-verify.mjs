#!/usr/bin/env node
// NodeKeep offline archive / checksum / release-notes validators.
// Pure Node built-ins only (no npm dependencies). Used by verify.yml, release.yml
// and the offline selftest; every archive is fully inspected BEFORE any entry is
// decompressed/extracted. See docs/release-process.md for the policy contract.
import { createHash } from 'node:crypto'
import { lstatSync, readFileSync, readdirSync } from 'node:fs'
import { basename, join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { inflateRawSync } from 'node:zlib'

export class ValidationError extends Error {
  constructor(message) {
    super(message)
    this.name = 'ValidationError'
  }
}

const fail = (message) => {
  throw new ValidationError(message)
}

const MAX_ENTRY_BYTES = 64 * 1024 * 1024
const MAX_TOTAL_BYTES = 128 * 1024 * 1024
const MAX_ENTRIES = 4096
const MAX_ENTRY_NAME_BYTES = 1024
const MAX_NOTES_BYTES = 64 * 1024
const OUTER_ARTIFACT_FILES = ['dist.zip', 'dist.zip.sha256', 'dist-build-info.txt']

const CRC_TABLE = (() => {
  const table = new Uint32Array(256)
  for (let n = 0; n < 256; n++) {
    let c = n
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1
    table[n] = c >>> 0
  }
  return table
})()

export function crc32(buf) {
  let c = 0xffffffff
  for (let i = 0; i < buf.length; i++) c = CRC_TABLE[(c ^ buf[i]) & 0xff] ^ (c >>> 8)
  return (c ^ 0xffffffff) >>> 0
}

const sha256 = (buf) => createHash('sha256').update(buf).digest('hex')
const gitBlobSha1 = (buf) =>
  createHash('sha1').update(`blob ${buf.length}\0`).update(buf).digest('hex')

const utf8Fatal = new TextDecoder('utf-8', { fatal: true })

const decodeUtf8Strict = (buf, what) => {
  try {
    return utf8Fatal.decode(buf)
  } catch {
    fail(`${what} is not valid UTF-8`)
  }
}

// Reject ASCII C0/C1 controls (except LF when allowLf), DEL, bidi/zero-width controls, BOM.
const hasForbiddenControls = (text, { allowLf = false, allowTab = false } = {}) => {
  for (const ch of text) {
    const code = ch.codePointAt(0)
    if (code === 0x0a) {
      if (allowLf) continue
      return true
    }
    if (code === 0x09) {
      if (allowTab) continue
      return true
    }
    if (code <= 0x1f || (code >= 0x7f && code <= 0x9f)) return true
    if (code === 0xfeff) return true
    if (code >= 0x200b && code <= 0x200f) return true
    if (code >= 0x202a && code <= 0x202e) return true
    if (code >= 0x2060 && code <= 0x206f) return true
  }
  return false
}

function validateEntryName(name) {
  if (typeof name !== 'string' || name.length === 0) fail('empty archive entry name')
  if (Buffer.byteLength(name, 'utf8') > MAX_ENTRY_NAME_BYTES) fail('archive entry name too long')
  if (hasForbiddenControls(name)) fail('control character in archive entry name')
  if (name.includes('\\')) fail('backslash in archive entry name')
  if (name.startsWith('/')) fail('absolute archive entry name')
  if (/^[A-Za-z]:/.test(name)) fail('drive-letter archive entry name')
  const isDir = name.endsWith('/')
  const trimmed = isDir ? name.slice(0, -1) : name
  if (!trimmed) fail('empty archive entry path')
  if (trimmed.length > MAX_ENTRY_NAME_BYTES) fail('archive entry path too long')
  const segments = trimmed.split('/')
  for (const seg of segments) {
    if (seg === '' || seg === '.' || seg === '..') fail(`invalid archive path segment: ${name}`)
  }
  return { isDir, path: trimmed }
}

function findEocd(buf) {
  if (buf.length < 22) fail('archive too small for zip EOCD')
  const min = Math.max(0, buf.length - 65557)
  for (let i = buf.length - 22; i >= min; i--) {
    if (buf.readUInt32LE(i) !== 0x06054b50) continue
    const commentLen = buf.readUInt16LE(i + 20)
    if (i + 22 + commentLen !== buf.length) continue
    const disk = buf.readUInt16LE(i + 4)
    const cdDisk = buf.readUInt16LE(i + 6)
    const entriesDisk = buf.readUInt16LE(i + 8)
    const entriesTotal = buf.readUInt16LE(i + 10)
    const cdSize = buf.readUInt32LE(i + 12)
    const cdOffset = buf.readUInt32LE(i + 16)
    if (disk !== 0 || cdDisk !== 0 || entriesDisk !== entriesTotal)
      fail('multi-disk zip is not allowed')
    if (entriesTotal === 0 || entriesTotal > MAX_ENTRIES)
      fail('zip entry count out of allowed range')
    if (entriesTotal === 0xffff || cdSize === 0xffffffff || cdOffset === 0xffffffff)
      fail('zip64 is not allowed')
    if (cdOffset + cdSize > i) fail('central directory is out of bounds')
    return { entriesTotal, cdSize, cdOffset, eocdOffset: i }
  }
  fail('zip EOCD not found')
}

function parseZipEntries(buf) {
  const eocd = findEocd(buf)
  let p = eocd.cdOffset
  const entries = []
  const seen = new Set()
  const seenFold = new Map()
  const localRanges = []
  for (let index = 0; index < eocd.entriesTotal; index++) {
    if (p + 46 > eocd.eocdOffset) fail('truncated central directory')
    if (buf.readUInt32LE(p) !== 0x02014b50) fail('bad central directory entry signature')
    const versionMadeBy = buf.readUInt16LE(p + 4)
    const flags = buf.readUInt16LE(p + 8)
    const method = buf.readUInt16LE(p + 10)
    const crc = buf.readUInt32LE(p + 16)
    const csize = buf.readUInt32LE(p + 20)
    const usize = buf.readUInt32LE(p + 24)
    const nameLen = buf.readUInt16LE(p + 28)
    const extraLen = buf.readUInt16LE(p + 30)
    const commentLen = buf.readUInt16LE(p + 32)
    const diskStart = buf.readUInt16LE(p + 34)
    const externalAttrs = buf.readUInt32LE(p + 38)
    const localOffset = buf.readUInt32LE(p + 42)
    const entryEnd = p + 46 + nameLen + extraLen + commentLen
    if (entryEnd > eocd.eocdOffset) fail('central directory entry is truncated')
    if (diskStart !== 0) fail('multi-disk zip entry is not allowed')
    if (flags & 0x0001 || flags & 0x0040 || flags & 0x2000)
      fail('encrypted zip entry is not allowed')
    if (method !== 0 && method !== 8) fail(`unsupported zip compression method ${method}`)
    if (csize === 0xffffffff || usize === 0xffffffff || localOffset === 0xffffffff)
      fail('zip64 is not allowed')
    const nameBytes = buf.subarray(p + 46, p + 46 + nameLen)
    const name = decodeUtf8Strict(nameBytes, 'archive entry name')
    const { isDir, path } = validateEntryName(name)
    if (seen.has(name)) fail(`duplicate archive entry: ${name}`)
    seen.add(name)
    const fold = name.toLowerCase()
    if (seenFold.has(fold) && seenFold.get(fold) !== name)
      fail(`case-insensitive duplicate archive entry: ${name}`)
    seenFold.set(fold, name)

    const host = versionMadeBy >> 8
    let unixMode = 0
    if (host === 3 || host === 19) {
      unixMode = (externalAttrs >>> 16) & 0xffff
      const fileType = unixMode & 0o170000
      if (fileType === 0o120000) fail(`symbolic link entry is not allowed: ${name}`)
      if (fileType !== 0 && fileType !== 0o100000 && fileType !== 0o040000) {
        fail(`special file entry is not allowed: ${name}`)
      }
      if (fileType === 0o040000 && !isDir) fail(`directory mode without trailing slash: ${name}`)
      if (fileType === 0o100000 && isDir) fail(`regular-file mode with trailing slash: ${name}`)
    }
    if (isDir) {
      if (csize !== 0 || usize !== 0 || crc !== 0) fail(`directory entry carries data: ${name}`)
    } else {
      if (usize > MAX_ENTRY_BYTES) fail(`archive entry too large: ${name}`)
    }

    if (localOffset + 30 > eocd.cdOffset) fail(`local header out of bounds: ${name}`)
    if (buf.readUInt32LE(localOffset) !== 0x04034b50) fail(`bad local header signature: ${name}`)
    const lflags = buf.readUInt16LE(localOffset + 6)
    const lmethod = buf.readUInt16LE(localOffset + 8)
    const lnameLen = buf.readUInt16LE(localOffset + 26)
    const lextraLen = buf.readUInt16LE(localOffset + 28)
    if (lmethod !== method) fail(`local/central method mismatch: ${name}`)
    if (lflags & 0x0001 || lflags & 0x0040 || lflags & 0x2000)
      fail(`encrypted local entry: ${name}`)
    const localNameEnd = localOffset + 30 + lnameLen
    if (localNameEnd > eocd.cdOffset) fail(`local header name out of bounds: ${name}`)
    const lname = decodeUtf8Strict(buf.subarray(localOffset + 30, localNameEnd), 'local entry name')
    if (lname !== name) fail(`local/central name mismatch: ${name}`)
    const dataStart = localNameEnd + lextraLen
    if (dataStart + csize > eocd.cdOffset) fail(`entry data out of bounds: ${name}`)
    if (isDir && csize !== 0) fail(`directory entry data out of bounds: ${name}`)
    localRanges.push({ start: localOffset, end: dataStart + csize, name })
    entries.push({
      index,
      name,
      path,
      isDir,
      method,
      flags,
      crc,
      csize,
      usize,
      dataStart,
      unixMode,
      host,
    })
    p = entryEnd
  }
  if (p !== eocd.cdOffset + eocd.cdSize) fail('central directory size mismatch')
  localRanges.sort((a, b) => a.start - b.start)
  for (let i = 1; i < localRanges.length; i++) {
    if (localRanges[i].start < localRanges[i - 1].end) fail('overlapping zip local entries')
  }
  return { entries, eocd }
}

function extractVerifiedFiles(buf, entries) {
  const files = new Map()
  let total = 0
  const dirs = new Set()
  for (const e of entries) {
    if (e.isDir) {
      dirs.add(e.path)
      continue
    }
    if (e.usize > MAX_ENTRY_BYTES) fail(`archive entry too large: ${e.name}`)
    total += e.usize
    if (total > MAX_TOTAL_BYTES) fail('archive total uncompressed size too large')
    const slice = buf.subarray(e.dataStart, e.dataStart + e.csize)
    let data
    if (e.method === 0) {
      if (e.csize !== e.usize) fail(`stored entry size mismatch: ${e.name}`)
      data = Buffer.from(slice)
    } else {
      try {
        data = inflateRawSync(slice, { maxOutputLength: Math.max(1, e.usize) })
      } catch {
        fail(`invalid deflate data: ${e.name}`)
      }
    }
    if (data.length !== e.usize) fail(`uncompressed size mismatch: ${e.name}`)
    if (crc32(data) !== e.crc) fail(`CRC mismatch: ${e.name}`)
    files.set(e.path, data)
  }
  return { files, dirs }
}

export function validateSha256File(buf, expectedFilename = 'dist.zip') {
  let text
  try {
    text = utf8Fatal.decode(buf)
  } catch {
    fail('sha256 file is not valid UTF-8')
  }
  if (hasForbiddenControls(text, { allowLf: true })) fail('sha256 file contains control characters')
  const escaped = expectedFilename.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  const re = new RegExp(`^([0-9a-f]{64})  ${escaped}\\n?$`)
  const match = re.exec(text)
  if (!match) {
    fail(`sha256 file must be exactly one line "<64 lowercase hex>  ${expectedFilename}"`)
  }
  return match[1]
}

export function computeDistManifest(files) {
  const rels = [...files.keys()].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0))
  let text = ''
  for (const rel of rels) {
    const buf = files.get(rel)
    text += `${rel}\t${buf.length}\t${sha256(buf)}\n`
  }
  return {
    count: rels.length,
    sha256: sha256(Buffer.from(text, 'utf8')),
    rels,
  }
}

function validateExpectedDistDir(expectedDir) {
  const files = new Map()
  const dirs = new Set()
  const walk = (absDir, relDir) => {
    for (const name of readdirSync(absDir)) {
      const abs = join(absDir, name)
      const rel = relDir ? `${relDir}/${name}` : name
      const st = lstatSync(abs)
      if (st.isSymbolicLink()) fail(`expected dist contains a symlink: ${rel}`)
      if (st.isDirectory()) {
        dirs.add(rel)
        walk(abs, rel)
      } else if (st.isFile()) {
        files.set(rel, readFileSync(abs))
      } else {
        fail(`expected dist contains a non-regular entry: ${rel}`)
      }
    }
  }
  walk(expectedDir, '')
  return { files, dirs }
}

function validateDistBoundary(entries) {
  const filePaths = new Set()
  const dirPaths = new Set()
  for (const e of entries) {
    if (e.isDir) {
      if (e.path !== 'dist' && !e.path.startsWith('dist/')) {
        fail(`directory entry outside dist/ boundary: ${e.name}`)
      }
      dirPaths.add(e.path)
    } else {
      if (!e.path.startsWith('dist/')) fail(`file entry outside dist/ boundary: ${e.name}`)
      const rel = e.path.slice('dist/'.length)
      if (!rel) fail(`invalid file entry under dist/: ${e.name}`)
      filePaths.add(rel)
    }
  }
  for (const rel of filePaths) {
    const parts = rel.split('/')
    for (let i = 1; i < parts.length; i++) {
      if (filePaths.has(parts.slice(0, i).join('/')))
        fail(`file path conflicts with directory: dist/${rel}`)
    }
  }
  for (const d of dirPaths) {
    const rel = d === 'dist' ? '' : d.slice('dist/'.length)
    if (rel && filePaths.has(rel)) fail(`directory entry conflicts with file: dist/${rel}`)
    if (rel) {
      const prefix = `dist/${rel}/`
      const used =
        [...filePaths].some((f) => `dist/${f}`.startsWith(prefix)) ||
        [...dirPaths].some((x) => x !== d && x.startsWith(prefix))
      if (!used) fail(`extra directory entry with no children: ${d}/`)
    }
  }
  return { filePaths, dirPaths }
}

export function validateDistZip(
  buf,
  { expectedDir, license, notices, expectedFileCount, expectedManifestSha256 } = {},
) {
  const { entries } = parseZipEntries(buf)
  // Boundary/path/type/duplicate/symlink validation completes before decompression.
  const names = new Set(entries.map((e) => e.name))
  if (!names.has('dist/LICENSE')) fail('archive is missing dist/LICENSE')
  if (!names.has('dist/THIRD_PARTY_NOTICES.md'))
    fail('archive is missing dist/THIRD_PARTY_NOTICES.md')
  if (entries.some((e) => e.name === 'dist/')) {
    // dist/ root directory entry is allowed (zip CLI emits it).
  }
  const { files, dirs } = extractVerifiedFiles(buf, entries)
  const boundary = validateDistBoundary(entries)
  const relFiles = new Map()
  for (const [full, data] of files) {
    if (!full.startsWith('dist/')) fail(`file outside dist/ boundary: ${full}`)
    relFiles.set(full.slice('dist/'.length), data)
  }
  if (relFiles.size === 0) fail('archive contains no files under dist/')
  if (!relFiles.has('LICENSE') || !relFiles.has('THIRD_PARTY_NOTICES.md')) {
    fail('archive is missing required notices under dist/')
  }
  if (license && !relFiles.get('LICENSE').equals(license))
    fail('dist/LICENSE is not byte-identical to repository LICENSE')
  if (notices && !relFiles.get('THIRD_PARTY_NOTICES.md').equals(notices)) {
    fail('dist/THIRD_PARTY_NOTICES.md is not byte-identical to public/THIRD_PARTY_NOTICES.md')
  }
  if (expectedDir) {
    const expected = validateExpectedDistDir(expectedDir)
    const expectedRels = [...expected.files.keys()].sort()
    const actualRels = [...relFiles.keys()].sort()
    if (expectedRels.length !== actualRels.length)
      fail('archive file count differs from built dist/')
    for (let i = 0; i < expectedRels.length; i++) {
      const rel = expectedRels[i]
      if (actualRels[i] !== rel) fail(`unexpected or missing archive entry under dist/: ${rel}`)
      if (!relFiles.get(rel).equals(expected.files.get(rel)))
        fail(`archive entry differs from built dist/: ${rel}`)
    }
    const allowedDirs = new Set(['dist'])
    for (const rel of expectedRels) {
      const parts = rel.split('/')
      for (let i = 1; i < parts.length; i++) allowedDirs.add(`dist/${parts.slice(0, i).join('/')}`)
      for (let i = 0; i < parts.length - 1; i++) {
        const d = `dist/${parts.slice(0, i + 1).join('/')}`
        if (!expected.dirs.has(parts.slice(0, i + 1).join('/'))) fail(`expected dir missing: ${d}`)
      }
    }
    for (const d of dirs) {
      if (d !== 'dist' && !d.startsWith('dist/')) fail(`directory outside dist/ boundary: ${d}`)
      if (expected.dirs.has(d.slice('dist/'.length))) continue
      if (allowedDirs.has(d)) continue
      fail(`extra directory entry: ${d}/`)
    }
  } else {
    for (const d of dirs) {
      if (d !== 'dist' && !d.startsWith('dist/')) fail(`directory outside dist/ boundary: ${d}`)
    }
  }
  const manifest = computeDistManifest(relFiles)
  if (typeof expectedFileCount === 'number' && manifest.count !== expectedFileCount) {
    fail(`dist file count ${manifest.count} differs from expected ${expectedFileCount}`)
  }
  if (expectedManifestSha256 && manifest.sha256 !== expectedManifestSha256) {
    fail('dist manifest SHA-256 differs from expected value')
  }
  return {
    files: relFiles,
    fileCount: manifest.count,
    manifestSha256: manifest.sha256,
    totalBytes: [...relFiles.values()].reduce((n, b) => n + b.length, 0),
    licenseSha256: sha256(relFiles.get('LICENSE')),
    noticesSha256: sha256(relFiles.get('THIRD_PARTY_NOTICES.md')),
    dirs,
    boundary,
  }
}

export function validateOuterArtifactZip(buf, expectedFiles = OUTER_ARTIFACT_FILES) {
  const { entries } = parseZipEntries(buf)
  if (entries.some((e) => e.isDir)) fail('artifact archive must not contain directory entries')
  const expected = [...expectedFiles].sort()
  const actual = entries.map((e) => e.name).sort()
  if (expected.length !== actual.length)
    fail('artifact archive must contain exactly the expected files')
  for (let i = 0; i < expected.length; i++) {
    if (expected[i] !== actual[i])
      fail(`unexpected or missing artifact archive entry: ${actual[i]}`)
  }
  // All entries are validated regular files at archive root before decompression.
  const { files } = extractVerifiedFiles(buf, entries)
  const out = new Map()
  for (const n of expectedFiles) {
    if (!files.has(n)) fail(`artifact archive missing: ${n}`)
    out.set(n, files.get(n))
  }
  return out
}

export function validateReleaseNotes(buf) {
  if (!Buffer.isBuffer(buf)) fail('release notes must be a buffer')
  if (buf.length === 0) fail('release notes must not be empty')
  if (buf.length > MAX_NOTES_BYTES) fail('release notes exceed size limit')
  let text
  try {
    text = utf8Fatal.decode(buf)
  } catch {
    fail('release notes must be valid UTF-8')
  }
  if (hasForbiddenControls(text, { allowLf: true }))
    fail('release notes contain forbidden control characters')
  if (!text.trim()) fail('release notes must not be blank')
  return text
}

export function parseStrictBuildInfo(buf) {
  let text
  try {
    text = utf8Fatal.decode(buf)
  } catch {
    fail('dist-build-info.txt is not valid UTF-8')
  }
  if (hasForbiddenControls(text, { allowLf: true }))
    fail('dist-build-info.txt contains control characters')
  if (!text.endsWith('\n')) fail('dist-build-info.txt must end with a newline')
  const lines = text.slice(0, -1).split('\n')
  const map = new Map()
  for (const line of lines) {
    if (!line) fail('dist-build-info.txt contains a blank line')
    const eq = line.indexOf('=')
    if (eq <= 0) fail(`malformed dist-build-info.txt line: ${line.slice(0, 60)}`)
    const key = line.slice(0, eq)
    const value = line.slice(eq + 1)
    if (!/^[a-z][a-z0-9_]*$/.test(key)) fail(`invalid dist-build-info.txt key: ${key}`)
    if (map.has(key)) fail(`duplicate dist-build-info.txt key: ${key}`)
    map.set(key, value)
  }
  return map
}

export { MAX_NOTES_BYTES, OUTER_ARTIFACT_FILES, gitBlobSha1, sha256 }

function parseCli(argv) {
  const [command, ...rest] = argv
  if (!['verify-dist', 'verify-dashboard'].includes(command))
    fail(
      'usage: nk-archive-verify.mjs verify-dist --zip <file> --sha256-file <file> [--expected-dir <dir>] --license <file> --notices <file> [--print-manifest-sha]',
    )
  const opts = {}
  for (let i = 0; i < rest.length; i++) {
    const a = rest[i]
    if (a === '--print-manifest-sha') {
      opts.printManifestSha = true
      continue
    }
    if (!a.startsWith('--')) fail(`unexpected argument: ${a}`)
    const key = a.slice(2)
    if (!['zip', 'sha256-file', 'expected-dir', 'license', 'notices'].includes(key)) {
      fail(`unexpected option: ${a}`)
    }
    const v = rest[++i]
    if (v === undefined) fail(`missing value for ${a}`)
    if (opts[key] !== undefined) fail(`duplicate option: ${a}`)
    opts[key] = v
  }
  for (const k of ['zip', 'sha256-file', 'license', 'notices']) {
    if (!opts[k]) fail(`missing required option --${k}`)
  }
  return { command, opts }
}

export function runArchiveCli(argv, io = { stdout: process.stdout, stderr: process.stderr }) {
  try {
    const { command, opts } = parseCli(argv)
    const name = command === 'verify-dashboard' ? 'nodekeep-dist.zip' : 'dist.zip'
    if (command === 'verify-dashboard' &&
        (basename(opts.zip) !== name || basename(opts['sha256-file']) !== name + '.sha256')) {
      fail('expected nodekeep-dist.zip and nodekeep-dist.zip.sha256')
    }
    const zip = readFileSync(opts.zip)
    const shaBuf = readFileSync(opts['sha256-file'])
    const declared = validateSha256File(shaBuf, name)
    const actual = sha256(zip)
    if (actual !== declared) fail(`${name} SHA-256 ${actual} differs from sha256 file ${declared}`)
    const license = readFileSync(opts.license)
    const notices = readFileSync(opts.notices)
    const info = validateDistZip(zip, {
      expectedDir: opts['expected-dir'] ? resolve(opts['expected-dir']) : undefined,
      license,
      notices,
    })
    if (opts.printManifestSha) {
      io.stdout.write(`${info.manifestSha256}\n`)
    } else {
      io.stdout.write(
        `${JSON.stringify({ zipSha256: actual, manifestSha256: info.manifestSha256, fileCount: info.fileCount, totalBytes: info.totalBytes, licenseSha256: info.licenseSha256, noticesSha256: info.noticesSha256 }, null, 2)}\n`,
      )
    }
    return 0
  } catch (error) {
    io.stderr.write(
      `nk-archive-verify: ${error instanceof Error ? error.message : String(error)}\n`,
    )
    return 1
  }
}

async function main() {
  const code = runArchiveCli(process.argv.slice(2), {
    stdout: process.stdout,
    stderr: process.stderr,
  })
  if (code !== 0) process.exitCode = code
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  await main()
}
