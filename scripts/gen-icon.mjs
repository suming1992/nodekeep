/*
 * 生成 public/ 下的全套 NodeKeep 原创品牌图标：盾构菱枢（双护翼六边形 + 中心守护菱核）。
 *
 *   pnpm gen:icon
 *
 * 三条产物分支：
 *   - favicon / pwa    带圆角底板，直接照原样显示；
 *   - apple-touch      满幅出血深底，iOS 自带圆角遮罩，避免裁切露白边；
 *   - maskable         满幅出血深底，图形缩至 MASKABLE_SCALE，确保落在中心 80% 安全圆内。
 *
 * 优先使用系统的 rsvg-convert(librsvg) 与 magick(ImageMagick 7)；
 * 若当前环境未安装，则回退到本机 Chromium/Edge Headless(CDP) + Python Pillow，不进 node_modules。
 */
import { execFileSync, spawn } from 'node:child_process'
import { existsSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const PUBLIC_DIR = fileURLToPath(new URL('../public/', import.meta.url))

const THEMES = {
  light: {
    plate: '#FFFFFF',
    plateBorder: '#E2E8F0',
    glowA: '#6366F1',
    glowB: '#A855F7',
    glowOpacity: '0.06',
    upperStart: '#4F46E5',
    upperEnd: '#6366F1',
    lowerStart: '#7C3AED',
    lowerEnd: '#9333EA',
    coreStart: '#312E81',
    coreEnd: '#1E1B4B',
  },
  dark: {
    plate: '#11131A',
    plateBorder: '#252A3D',
    glowA: '#6366F1',
    glowB: '#A855F7',
    glowOpacity: '0.18',
    upperStart: '#818CF8',
    upperEnd: '#6366F1',
    lowerStart: '#C084FC',
    lowerEnd: '#8B5CF6',
    coreStart: '#FFFFFF',
    coreEnd: '#E0E7FF',
  },
}

const PLATE_RADIUS = 114 // 512 的 ~22%
const MASKABLE_SCALE = 0.78
const APPLE_SCALE = 0.88

// 180° 中心对称双护翼，形成带流量开口的六边形盾构轮廓
const UPPER_WING_PATH = 'M124 286V186Q124 164 143 153L237 99Q256 88 275 99L366 151'
const LOWER_WING_PATH = 'M388 226V326Q388 348 369 359L275 413Q256 424 237 413L146 361'

const svg = (theme, { radius = PLATE_RADIUS, scale = 1 } = {}) => {
  const t = THEMES[theme]
  const idPrefix = `nk-${theme}-${radius ? 'r' : 'b'}`
  const transform =
    scale === 1 ? '' : ` transform="translate(256 256) scale(${scale}) translate(-256 -256)"`

  const borderRect = radius
    ? `\n  <rect x="4" y="4" width="504" height="504" rx="${radius - 4}" fill="none" stroke="${t.plateBorder}" stroke-width="8"/>`
    : ''

  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512">
  <defs>
    <radialGradient id="${idPrefix}-glow" cx="28%" cy="20%" r="76%">
      <stop offset="0%" stop-color="${t.glowA}" stop-opacity="${t.glowOpacity}"/>
      <stop offset="58%" stop-color="${t.glowB}" stop-opacity="0.06"/>
      <stop offset="100%" stop-color="${t.plate}" stop-opacity="0"/>
    </radialGradient>
    <linearGradient id="${idPrefix}-upper" x1="124" y1="286" x2="366" y2="120" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="${t.upperStart}"/>
      <stop offset="100%" stop-color="${t.upperEnd}"/>
    </linearGradient>
    <linearGradient id="${idPrefix}-lower" x1="388" y1="226" x2="146" y2="392" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="${t.lowerStart}"/>
      <stop offset="100%" stop-color="${t.lowerEnd}"/>
    </linearGradient>
    <linearGradient id="${idPrefix}-core" x1="210" y1="210" x2="302" y2="302" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="${t.coreStart}"/>
      <stop offset="100%" stop-color="${t.coreEnd}"/>
    </linearGradient>
  </defs>
  <rect width="512" height="512"${radius ? ` rx="${radius}"` : ''} fill="${t.plate}"/>
  <rect width="512" height="512"${radius ? ` rx="${radius}"` : ''} fill="url(#${idPrefix}-glow)"/>${borderRect}
  <g${transform}>
    <path d="${UPPER_WING_PATH}" fill="none" stroke="url(#${idPrefix}-upper)" stroke-width="46" stroke-linecap="round" stroke-linejoin="round"/>
    <path d="${LOWER_WING_PATH}" fill="none" stroke="url(#${idPrefix}-lower)" stroke-width="46" stroke-linecap="round" stroke-linejoin="round"/>
    <rect x="210" y="210" width="92" height="92" rx="22" transform="rotate(45 256 256)" fill="url(#${idPrefix}-core)"/>
  </g>
</svg>
`
}

const hasCommand = (cmd, args = ['--version']) => {
  try {
    execFileSync(cmd, args, { stdio: 'ignore' })
    return true
  } catch {
    return false
  }
}

const run = (cmd, args) => {
  try {
    execFileSync(cmd, args, { stdio: 'pipe' })
  } catch (error) {
    const detail = error.stderr?.toString().trim() || error.message
    throw new Error(`${cmd} 执行失败: ${detail}`)
  }
}

const findBrowser = () => {
  const candidates = [
    process.env.CHROME_PATH,
    'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe',
    'C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe',
    'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
    'C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe',
    '/usr/bin/chromium',
    '/usr/bin/chromium-browser',
    '/usr/bin/google-chrome',
  ].filter(Boolean)

  for (const p of candidates) {
    if (existsSync(p)) return p
  }
  return null
}

const findPython = () => {
  for (const cmd of ['python', 'python3', 'py']) {
    if (hasCommand(cmd, ['-c', 'import PIL'])) return cmd
  }
  return null
}

const renderWithBrowserAndPillow = async (jobs, icoSpecs, tmp) => {
  const browserPath = findBrowser()
  const pythonCmd = findPython()
  if (!browserPath || !pythonCmd) {
    console.error(
      '找不到 rsvg-convert/magick，且缺少回退工具（Chromium/Edge 或 Python Pillow）。\n' +
        'Arch: pacman -S librsvg imagemagick; Debian: apt install librsvg2-bin imagemagick',
    )
    process.exit(1)
  }

  const profileDir = join(tmp, 'browser-profile')
  const port = 19222 + Math.floor(Math.random() * 10000)
  const child = spawn(
    browserPath,
    [
      '--headless=new',
      '--disable-gpu',
      '--no-sandbox',
      '--disable-extensions',
      '--disable-background-networking',
      `--user-data-dir=${profileDir}`,
      `--remote-debugging-port=${port}`,
      'about:blank',
    ],
    { stdio: 'ignore' },
  )

  const waitForDebugger = async () => {
    for (let i = 0; i < 60; i++) {
      try {
        const res = await fetch(`http://127.0.0.1:${port}/json/list`)
        if (res.ok) {
          const targets = await res.json()
          const page = targets.find((item) => item.type === 'page' && item.webSocketDebuggerUrl)
          if (page) return page.webSocketDebuggerUrl
        }
      } catch {
        // retry
      }
      await new Promise((r) => setTimeout(r, 150))
    }
    throw new Error('等待 Headless 浏览器调试端口超时')
  }

  try {
    const wsUrl = await waitForDebugger()
    const ws = new WebSocket(wsUrl)
    await new Promise((resolve, reject) => {
      ws.addEventListener('open', resolve, { once: true })
      ws.addEventListener('error', reject, { once: true })
    })

    let seq = 1
    const pending = new Map()
    ws.addEventListener('message', (event) => {
      const msg = JSON.parse(event.data.toString())
      if (msg.id && pending.has(msg.id)) {
        const { resolve, reject } = pending.get(msg.id)
        pending.delete(msg.id)
        if (msg.error) reject(new Error(msg.error.message))
        else resolve(msg.result)
      }
    })

    const send = (method, params = {}) =>
      new Promise((resolve, reject) => {
        const id = seq++
        pending.set(id, { resolve, reject })
        ws.send(JSON.stringify({ id, method, params }))
      })

    await send('Page.enable')
    await send('Emulation.setDefaultBackgroundColorOverride', {
      color: { r: 0, g: 0, b: 0, a: 0 },
    })

    const renderSvgToPng = async (svgPath, size, outPath) => {
      const htmlPath = join(tmp, `render-${size}-${seq}.html`)
      const fileUrl = pathToFileURL(svgPath).href
      writeFileSync(
        htmlPath,
        `<!doctype html><html><head><meta charset="utf-8"><style>
html,body{margin:0;padding:0;width:${size}px;height:${size}px;background:transparent;overflow:hidden;}
img{display:block;width:${size}px;height:${size}px;}
</style></head><body><img src="${fileUrl}" width="${size}" height="${size}"></body></html>`,
      )
      await send('Emulation.setDeviceMetricsOverride', {
        width: size,
        height: size,
        deviceScaleFactor: 1,
        mobile: false,
      })
      await send('Page.navigate', { url: pathToFileURL(htmlPath).href })
      await new Promise((r) => setTimeout(r, 120))
      const { data } = await send('Page.captureScreenshot', {
        format: 'png',
        omitBackground: true,
        clip: { x: 0, y: 0, width: size, height: size, scale: 1 },
      })
      writeFileSync(outPath, Buffer.from(data, 'base64'))
    }

    for (const job of jobs) {
      await renderSvgToPng(job.source, job.size, job.out)
    }
    for (const spec of icoSpecs) {
      await renderSvgToPng(spec.source, spec.size, spec.out)
    }

    ws.close()
  } finally {
    child.kill()
  }

  const pyScript = join(tmp, 'finalize.py')
  const pngPaths = jobs.map((j) => j.out)
  const icoInputs = icoSpecs.map((s) => s.out)
  const icoOut = join(PUBLIC_DIR, 'favicon.ico')
  writeFileSync(
    pyScript,
    `
import struct
from pathlib import Path
from PIL import Image

png_paths = ${JSON.stringify(pngPaths)}
ico_inputs = ${JSON.stringify(icoInputs)}
ico_out = ${JSON.stringify(icoOut)}

for p in png_paths:
    im = Image.open(p).convert('RGBA')
    im.save(p, format='PNG', optimize=True)

frames = []
for p in ico_inputs:
    im = Image.open(p).convert('RGBA')
    buf_path = Path(p + '.clean.png')
    im.save(buf_path, format='PNG', optimize=True)
    frames.append((im.width, im.height, buf_path.read_bytes()))

header = struct.pack('<HHH', 0, 1, len(frames))
offset = 6 + 16 * len(frames)
entries = []
blobs = []
for w, h, data in frames:
    entries.append(struct.pack('<BBBBHHII', w if w < 256 else 0, h if h < 256 else 0, 0, 0, 1, 32, len(data), offset))
    blobs.append(data)
    offset += len(data)
Path(ico_out).write_bytes(header + b''.join(entries) + b''.join(blobs))
`,
  )
  run(pythonCmd, [pyScript])
}

const tmp = mkdtempSync(join(tmpdir(), 'nodekeep-icon-'))
const written = []

const emitSvg = (name, source) => {
  const out = join(PUBLIC_DIR, name)
  writeFileSync(out, source)
  written.push(name)
  return out
}

const main = async () => {
  try {
    const light = svg('light')
    const dark = svg('dark')

    emitSvg('favicon.svg', light)
    const darkRoundedSvg = emitSvg('favicon-dark.svg', dark)
    emitSvg('icon.svg', dark)

    const maskableSvg = join(tmp, 'maskable.svg')
    writeFileSync(maskableSvg, svg('dark', { radius: 0, scale: MASKABLE_SCALE }))

    const appleSvg = join(tmp, 'apple.svg')
    writeFileSync(appleSvg, svg('dark', { radius: 0, scale: APPLE_SCALE }))

    const pngJobs = [
      { source: darkRoundedSvg, size: 192, name: 'pwa-192x192.png' },
      { source: darkRoundedSvg, size: 512, name: 'pwa-512x512.png' },
      { source: maskableSvg, size: 192, name: 'pwa-maskable-192x192.png' },
      { source: maskableSvg, size: 512, name: 'pwa-maskable-512x512.png' },
      { source: appleSvg, size: 180, name: 'apple-touch-icon.png' },
    ].map((job) => ({ ...job, out: join(PUBLIC_DIR, job.name) }))

    const icoSpecs = [16, 32, 48].map((size) => ({
      source: darkRoundedSvg,
      size,
      out: join(tmp, `ico-${size}.png`),
    }))

    if (hasCommand('rsvg-convert') && hasCommand('magick')) {
      for (const job of pngJobs) {
        run('rsvg-convert', [
          '-w',
          String(job.size),
          '-h',
          String(job.size),
          job.source,
          '-o',
          job.out,
        ])
      }
      for (const spec of icoSpecs) {
        run('rsvg-convert', [
          '-w',
          String(spec.size),
          '-h',
          String(spec.size),
          spec.source,
          '-o',
          spec.out,
        ])
      }
      run('magick', [...icoSpecs.map((s) => s.out), join(PUBLIC_DIR, 'favicon.ico')])

      const pngs = readdirSync(PUBLIC_DIR).filter((f) => f.endsWith('.png'))
      run('magick', ['mogrify', '-strip', ...pngs.map((f) => join(PUBLIC_DIR, f))])
    } else {
      await renderWithBrowserAndPillow(pngJobs, icoSpecs, tmp)
    }

    for (const job of pngJobs) written.push(job.name)
    written.push('favicon.ico')
  } finally {
    try {
      rmSync(tmp, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 })
    } catch {
      // ignore transient Windows file lock after headless browser exit
    }
  }

  for (const name of written) console.log(`  ✓ public/${name}`)
}

main()
