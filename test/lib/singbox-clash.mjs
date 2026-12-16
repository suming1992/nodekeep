import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { randomUUID } from 'node:crypto'
import { copyFile, mkdtemp, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { waitFor } from './cdp.mjs'
import { findFreePort } from './ports.mjs'

// Explicit opt-in only. No existing control endpoint, home directory or inbound.
export async function withSingboxClash(binary, single, run) {
  const port = await findFreePort()
  const addr = '127.0.0.1:' + port
  const password = randomUUID()
  const work = await mkdtemp(join(tmpdir(), 'zashboard-clash-'))
  const exe = join(work, process.platform === 'win32' ? 'sing-box.exe' : 'sing-box')
  let child, closed
  try {
    await copyFile(binary, exe)
    const config = join(work, 'config.json')
    await writeFile(
      config,
      JSON.stringify({
        outbounds: [
          { type: 'selector', tag: 'ClashGroup', outbounds: ['Node-A'] },
          { type: 'direct', tag: 'Node-A' },
        ],
        route: {
          final: 'ClashGroup',
          rules: single ? [{ domain: ['val.invalid'], action: 'route', outbound: 'Node-A' }] : [],
        },
        experimental: { clash_api: { external_controller: addr, secret: password } },
      }),
    )
    child = spawn(exe, ['-D', work, '-c', config, '--disable-color', 'run'], {
      cwd: work,
      windowsHide: true,
      env: {
        SystemRoot: process.env.SystemRoot,
        HOME: work,
        USERPROFILE: work,
        APPDATA: work,
        LOCALAPPDATA: work,
        TMP: work,
        TEMP: work,
        TMPDIR: work,
      },
    })
    let startError
    child.once('error', (error) => {
      startError = error
    })
    closed = new Promise((resolve) => child.once('close', resolve))
    let output = ''
    for (const stream of [child.stdout, child.stderr])
      stream.on('data', (chunk) => (output += chunk))
    await waitFor(() => startError || output.includes(addr) || child.exitCode !== null, {
      timeout: 6000,
    })
    if (startError) throw startError
    assert.ok(output.includes(addr) && child.exitCode === null, 'sing-box listener failed')
    const read = async (path) => {
      const res = await fetch('http://' + addr + path, {
        redirect: 'error',
        signal: AbortSignal.timeout(3000),
        headers: { authorization: 'Bearer ' + password },
      })
      assert.equal(res.status, 200)
      return res.json()
    }
    const { version } = await read('/version')
    const { rules } = await read('/rules')
    console.log({ version, addr, rules })
    assert.match(version, /\b1\.12\.14\b/)
    if (single) assert.equal(rules.length, 1)
    else assert.equal(rules, null)
    await run({ port, password })
  } finally {
    if (child?.exitCode === null) child.kill()
    await closed
    await rm(work, { recursive: true, force: true, maxRetries: 3 })
    console.log('sing-box stopped and scratch directory removed', addr)
  }
}
