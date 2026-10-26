import fs from 'node:fs/promises'
import path from 'node:path'
import { pathToFileURL } from 'node:url'
const playwright = await import(
  process.env.CONCEPT_PLAYWRIGHT_MODULE ? pathToFileURL(process.env.CONCEPT_PLAYWRIGHT_MODULE).href : 'playwright'
)
const browser = await playwright.chromium.launch({
  headless: true,
  ...(process.env.CONCEPT_BROWSER_CHANNEL ? { channel: process.env.CONCEPT_BROWSER_CHANNEL } : {}),
  args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'],
})
const errors = []
const page = await browser.newPage({ viewport: { width: 1366, height: 768 } })
page.setDefaultTimeout(15000)
const watchdog = setTimeout(() => {
  console.error('Scene fixture timeout')
  void browser.close().finally(() => process.exit(1))
}, 90000)
page.on('pageerror', error => {
  errors.push(error.message)
  console.error('Runtime:', error.message)
})
page.on('console', message => {
  if (message.type() === 'error' || message.type() === 'warning')
    console.error(message.type(), message.text().slice(0, 500))
})
const root = path.resolve('.cache/scene-harness')
try {
  await fs.mkdir('reports/ui', { recursive: true })
  await page.route('https://concept.test/**', async route => {
    const requested = new URL(route.request().url()).pathname
    const file = path.resolve(root, '.' + requested)
    if (!file.startsWith(root + path.sep)) {
      await route.abort()
      return
    }
    try {
      const bytes = await fs.readFile(file)
      await route.fulfill({
        body: bytes,
        contentType: file.endsWith('.js')
          ? 'text/javascript'
          : file.endsWith('.css')
            ? 'text/css'
            : 'application/octet-stream',
      })
    } catch {
      await route.fulfill({
        contentType: 'text/html',
        body: '<!doctype html><html><head><meta charset="utf-8"></head><body><div id="app"></div></body></html>',
      })
    }
  })
  async function clickLabel(title) {
    const box = await page.locator('.node-label').filter({ hasText: title }).boundingBox()
    if (!box) throw Error('Missing scene label: ' + title)
    await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2)
  }
  await page.goto('https://concept.test/scene')
  for (const css of (await fs.readdir(root)).filter(name => name.endsWith('.css')))
    await page.addStyleTag({ content: await fs.readFile(path.join(root, css), 'utf8') })
  await page.addScriptTag({ content: await fs.readFile(path.join(root, 'scene.js'), 'utf8') })
  await page.getByRole('navigation', { name: 'Knowledge space navigation' }).waitFor()
  await page.waitForTimeout(1500)
  await page.screenshot({ path: 'reports/ui/scene-initial.png' })
  console.log(
    'Initial state',
    await page.evaluate(() => ({
      camera: window.conceptSceneFixture?.camera,
      labels: [...document.querySelectorAll('.node-label')].map(el => ({
        text: el.textContent,
        rect: el.getBoundingClientRect().toJSON(),
      })),
    }))
  )
  await page.locator('.node-label').filter({ hasText: 'Explore ideas' }).waitFor()
  const label = await page.locator('.node-label').first().boundingBox()
  if (!label || label.x < 0 || label.x + label.width > 1366 || label.y < 0 || label.y + label.height > 768)
    throw Error('Starter topic is outside the viewport')
  console.log('Starter topic is visible')
  if ((await page.locator('.node-label').count()) !== 7)
    throw Error('Pack overview must show three main aspects and their direct children')
  const pixels = await page.screenshot()
  const meshPixels = await page.evaluate(async encoded => {
    const image = new Image()
    image.src = 'data:image/png;base64,' + encoded
    await image.decode()
    const canvas = document.createElement('canvas')
    canvas.width = image.width
    canvas.height = image.height
    const context = canvas.getContext('2d')
    context.drawImage(image, 0, 0)
    const data = context.getImageData(0, 0, image.width, image.height).data
    let bright = 0
    for (let i = 0; i < data.length; i += 4) if (data[i] > 30 && data[i + 2] > 60 && data[i + 1] < 180) bright++
    return bright
  }, pixels.toString('base64'))
  if (meshPixels < 100) throw Error('The starter label exists but its WebGL mesh is not rendered')
  console.log('Starter mesh pixels verified:', meshPixels)
  async function cyanPixels() {
    const encoded = (await page.screenshot()).toString('base64')
    return page.evaluate(async encoded => {
      const image = new Image()
      image.src = 'data:image/png;base64,' + encoded
      await image.decode()
      const canvas = document.createElement('canvas')
      canvas.width = image.width
      canvas.height = image.height
      const ctx = canvas.getContext('2d')
      ctx.drawImage(image, 0, 0)
      const data = ctx.getImageData(300, 140, image.width - 600, image.height - 290).data
      let count = 0
      for (let i = 0; i < data.length; i += 4)
        if (data[i] < 150 && data[i + 1] > Math.max(130, data[i] * 1.6) && data[i + 2] > 150) count++
      return count
    }, encoded)
  }
  const visibleRelations = await cyanPixels()
  await page.getByRole('button', { name: /Layers & relations/ }).click()
  await page.getByRole('button', { name: 'Hide relations', exact: true }).click()
  await page.waitForTimeout(250)
  const hiddenRelations = await cyanPixels()
  if (visibleRelations < 100 || hiddenRelations > visibleRelations * 0.7)
    throw Error('The relation panel does not control the rendered lines: ' + visibleRelations + ' / ' + hiddenRelations)
  await page.getByRole('button', { name: 'All relations', exact: true }).click()
  await page.getByText('Connections', { exact: true }).dblclick()
  if ((await page.evaluate(() => window.conceptSceneFixture.overlays)).join(',') !== 'links')
    throw Error('Double-click failed to isolate a relation layer')
  await page.getByRole('button', { name: /Layers & relations/ }).click()
  async function dialog(title) {
    await page.getByRole('dialog', { name: title, exact: true }).waitFor()
    if ((await page.getByRole('dialog').count()) !== 1) throw Error('Overlapping modal windows')
    await page.waitForFunction(() => document.querySelector('[role="dialog"]')?.contains(document.activeElement))
  }
  await page.keyboard.press('n')
  await dialog('Learning Progress')
  await page.keyboard.press('b')
  await dialog('Pinned notes')
  await page.keyboard.press('b')
  await page.getByRole('dialog').waitFor({ state: 'hidden' })
  await page.keyboard.press('b')
  await dialog('Pinned notes')
  await page.keyboard.press('n')
  await dialog('Learning Progress')
  await page.keyboard.press('m')
  await dialog('Map')
  await page.keyboard.press('t')
  await dialog('Settings')
  await page.keyboard.press('y')
  await dialog('Your knowledge spaces')
  await page.keyboard.press('n')
  await dialog('Learning Progress')
  await page.keyboard.press('n')
  await page.getByRole('dialog').waitFor({ state: 'hidden' })
  await page.keyboard.press('Control+k')
  await dialog('Find a note')
  await page.getByRole('textbox').fill('nnnbbb')
  await dialog('Find a note')
  await page.keyboard.press('Escape')
  await page.getByRole('dialog').waitFor({ state: 'hidden' })
  const camera = () => page.evaluate(() => JSON.parse(JSON.stringify(window.conceptSceneFixture.camera)))
  const distance = (a, b) => Math.hypot(...a.map((v, i) => v - b[i]))
  const beforeOrbit = await camera()
  await page.mouse.move(1000, 180)
  await page.mouse.down()
  await page.mouse.move(1120, 240, { steps: 12 })
  await page.mouse.up()
  await page.waitForTimeout(700)
  const afterOrbit = await camera()
  if (distance(beforeOrbit.position, afterOrbit.position) < 1) throw Error('Mouse orbit stopped working')
  await page.mouse.wheel(0, -160)
  await page.waitForTimeout(700)
  const afterZoom = await camera()
  if (Math.abs(distance(afterOrbit.position, afterOrbit.target) - distance(afterZoom.position, afterZoom.target)) < 0.2)
    throw Error('Mouse wheel zoom stopped working')
  await page.getByRole('button', { name: 'Toggle fly mode', exact: true }).click()
  for (let i = 0; i < 3; i++) {
    if ((await page.evaluate(() => window.conceptSceneFixture.mode)) !== 'fly')
      throw Error('Fly did not enter from a focused control')
    await page.keyboard.press('f')
    if ((await page.evaluate(() => window.conceptSceneFixture.mode)) === 'fly') throw Error('F did not exit Fly')
    await page.keyboard.press('f')
  }
  await clickLabel('Explore ideas')
  if ((await page.evaluate(() => window.conceptSceneFixture.mode)) !== 'fly')
    throw Error('A note click silently exited Fly')
  await page.waitForTimeout(250)
  const beforeLook = await camera()
  await page.mouse.move(1000, 180)
  await page.mouse.down()
  await page.mouse.move(1110, 220, { steps: 12 })
  await page.mouse.up()
  await page.waitForTimeout(200)
  const afterLook = await camera()
  if (distance(beforeLook.position, afterLook.position) > 0.05)
    throw Error(
      'Fly mouse look orbited around a note: ' +
        JSON.stringify({ beforeLook, afterLook, mode: await page.evaluate(() => window.conceptSceneFixture.mode) })
    )
  if (distance(beforeLook.target, afterLook.target) < 1) throw Error('Fly mouse look did not rotate')
  await page.keyboard.press('f')
  await page.waitForTimeout(150)
  if (distance(afterLook.position, (await camera()).position) > 0.05) throw Error('Leaving Fly jumped the camera')
  await page.keyboard.press('f')
  const beforeFly = await camera()
  await page.keyboard.down('w')
  await page.waitForTimeout(400)
  await page.keyboard.up('w')
  const afterFly = await camera()
  if (distance(beforeFly.position, afterFly.position) < 1) throw Error('Fly movement stopped working')
  await page.keyboard.press('n')
  await dialog('Learning Progress')
  const paused = await camera()
  await page.keyboard.down('w')
  await page.waitForTimeout(200)
  await page.keyboard.up('w')
  if (distance(paused.position, (await camera()).position) > 0.05)
    throw Error('Fly movement continued beneath a window')
  await page.keyboard.press('n')
  await page.keyboard.press('Escape')
  await page.getByRole('button', { name: 'Show current system', exact: true }).click()
  await page.waitForTimeout(2400)
  await clickLabel('Explore ideas')
  await page.waitForTimeout(1500)
  if ((await page.locator('.node-label').count()) !== 3)
    throw Error('The starter system must show its anchor and both children')
  if (!(await page.evaluate(() => window.conceptSceneFixture.focus.rootNodeId.endsWith(':welcome'))))
    throw Error('Focusing a topic did not enter its system immediately')
  const summaryTop = await page.locator('.note-summary').boundingBox()
  if (summaryTop.y > 100) throw Error('The note summary covers the focused system')
  await page.screenshot({ path: 'reports/ui/scene-system.png' })
  await page.waitForTimeout(2200)
  const cameraBeforeResize = await page.evaluate(() => JSON.parse(JSON.stringify(window.conceptSceneFixture.camera)))
  await page.setViewportSize({ width: 1280, height: 720 })
  await page.waitForTimeout(500)
  const cameraAfterResize = await page.evaluate(() => JSON.parse(JSON.stringify(window.conceptSceneFixture.camera)))
  if (Math.hypot(...cameraBeforeResize.position.map((v, i) => v - cameraAfterResize.position[i])) > 0.6)
    throw Error('Resizing reset the orbit view')
  await page.setViewportSize({ width: 1366, height: 768 })
  await clickLabel('Build a topic')
  await page.waitForTimeout(1500)
  if ((await page.locator('.node-label').count()) !== 2)
    throw Error('Nested focus did not immediately reveal the next children')
  await page.keyboard.press('Alt+ArrowLeft')
  await page.waitForTimeout(1500)
  if ((await page.locator('.node-label').count()) !== 3) throw Error('Back lost the previous system')
  await page.locator('canvas').click({ position: { x: 900, y: 400 } })
  const expectedNeighbor = await page.evaluate(() => window.conceptSceneFixture.neighbors[0])
  await page.keyboard.press('1')
  if ((await page.evaluate(() => window.conceptSceneFixture.selected)) !== expectedNeighbor)
    throw Error('Number navigation disagrees with the compass')
  if ((await page.evaluate(() => window.conceptSceneFixture.focus.rootNodeId)).endsWith(':topics')) {
    await page.keyboard.press('Alt+ArrowLeft')
    await page.waitForTimeout(1500)
  }
  const beforeTab = await page.evaluate(() => window.conceptSceneFixture.selected)
  await page.keyboard.press('Tab')
  if ((await page.evaluate(() => window.conceptSceneFixture.selected)) === beforeTab)
    throw Error('Scene Tab failed to cycle neighbors')
  await page.keyboard.press('.')
  if ((await page.evaluate(() => window.conceptSceneFixture.overlays)).join(',') !== 'paths')
    throw Error('Relation cycling failed')
  await page.keyboard.press('Alt+Shift+1')
  if ((await page.evaluate(() => window.conceptSceneFixture.overlays)).join(',') !== 'links')
    throw Error('Indexed relation selection failed')
  await page.keyboard.press('Alt+ArrowLeft')
  await page.waitForTimeout(1200)
  await clickLabel('Explore ideas')
  await page.waitForTimeout(1200)

  await page.keyboard.press('e')
  await page.getByRole('textbox', { name: 'Title', exact: true }).fill('Recovered scene draft')
  await page.keyboard.press('Control+k')
  await page.getByRole('button', { name: 'Keep draft', exact: true }).waitFor()
  if ((await page.getByRole('dialog').count()) !== 1) throw Error('A dirty editor was covered by another window')
  await page.getByRole('button', { name: 'Keep draft', exact: true }).click()
  await dialog('Find a note')
  await page.keyboard.press('Escape')
  await page.keyboard.press('e')
  if ((await page.getByRole('textbox', { name: 'Title', exact: true }).inputValue()) !== 'Recovered scene draft')
    throw Error('Window switching lost the draft')
  await page.keyboard.press('Escape')
  await page.getByRole('button', { name: 'Discard draft', exact: true }).click()
  await page.waitForTimeout(900)
  await page.keyboard.press('e')
  if ((await page.getByRole('textbox', { name: 'Title', exact: true }).inputValue()) === 'Recovered scene draft')
    throw Error('A late autosave resurrected the discarded draft')
  await page.keyboard.press('Escape')
  await page.evaluate(() => window.conceptSceneFixture.moveAuthored())
  await page.waitForTimeout(700)
  await page.screenshot({ path: 'reports/ui/scene-authored.png' })
  await page.setViewportSize({ width: 800, height: 600 })
  await page.waitForTimeout(300)
  const dock = await page.locator('.navigation-rail').boundingBox(),
    mode = await page.locator('.mode-indicator').boundingBox()
  if (
    !dock ||
    !mode ||
    mode.y < dock.y ||
    mode.y + mode.height > dock.y + dock.height ||
    mode.x < dock.x ||
    mode.x + mode.width > dock.x + dock.width
  )
    throw Error('Mode indicator overlaps outside the navigation dock')
  if (await page.locator('.navigation-rail').evaluate(el => el.scrollWidth > el.clientWidth))
    throw Error('Navigation dock overflows at 800px')
  const summary = await page.locator('.note-summary').boundingBox(),
    settings = await page.getByTitle('Settings (T)').boundingBox()
  if (
    summary &&
    settings &&
    summary.x < settings.x + settings.width &&
    summary.x + summary.width > settings.x &&
    summary.y < settings.y + settings.height &&
    summary.y + summary.height > settings.y
  )
    throw Error('Compact note summary overlaps Settings')
  await page.screenshot({ path: 'reports/ui/scene-800.png' })
  await page.getByRole('button', { name: 'Toggle fly mode', exact: true }).click()
  if (await page.locator('.navigation-rail').evaluate(el => el.scrollWidth > el.clientWidth))
    throw Error('Fly hints overflow the compact navigation dock')
  await page.screenshot({ path: 'reports/ui/scene-fly-800.png' })
  await page.keyboard.press('f')
  await page.goto('https://concept.test/scene?legacy=1')
  await page.setViewportSize({ width: 1366, height: 768 })
  for (const css of (await fs.readdir(root)).filter(name => name.endsWith('.css')))
    await page.addStyleTag({ content: await fs.readFile(path.join(root, css), 'utf8') })
  await page.addScriptTag({ content: await fs.readFile(path.join(root, 'scene.js'), 'utf8') })
  await page.locator('.node-label').filter({ hasText: 'Your knowledge space' }).waitFor()
  await page.waitForTimeout(800)
  if ((await page.locator('.node-label').count()) !== 3) throw Error('Legacy starter nodes disappeared')
  if (!(await page.evaluate(() => window.conceptSceneFixture.nodes.every(note => note.connections.length === 0))))
    throw Error('Legacy fixture must have no invented semantic relations')
  async function structurePixels() {
    const encoded = (await page.screenshot()).toString('base64')
    return page.evaluate(async encoded => {
      const image = new Image()
      image.src = 'data:image/png;base64,' + encoded
      await image.decode()
      const canvas = document.createElement('canvas')
      canvas.width = image.width
      canvas.height = image.height
      const ctx = canvas.getContext('2d')
      ctx.drawImage(image, 0, 0)
      const data = ctx.getImageData(280, 150, image.width - 560, image.height - 320).data
      let count = 0
      for (let i = 0; i < data.length; i += 4)
        if (data[i] < 170 && data[i + 1] > Math.max(80, data[i]) && data[i + 2] > data[i + 1] * 1.2) count++
      return count
    }, encoded)
  }
  const linksVisible = await structurePixels()
  await page.getByRole('button', { name: /Layers & relations/ }).click()
  await page.getByRole('checkbox', { name: 'System links', exact: true }).uncheck()
  await page.waitForTimeout(200)
  const linksHidden = await structurePixels()
  if (linksVisible - linksHidden < 100)
    throw Error('Legacy membership links are not visible: ' + linksVisible + '/' + linksHidden)
  await page.getByRole('checkbox', { name: 'System links', exact: true }).check()
  await page.getByRole('button', { name: /Layers & relations/ }).click()
  await clickLabel('Your knowledge space')
  await page.waitForTimeout(1700)
  await clickLabel('Author your notes')
  await page.waitForTimeout(1700)
  await page.mouse.move(950, 220)
  await page.mouse.down()
  await page.mouse.move(1040, 250, { steps: 10 })
  await page.mouse.up()
  await page.waitForTimeout(600)
  async function assertCompass() {
    const state = await page.evaluate(() => ({
      hud: window.conceptSceneFixture.hud,
      root: window.conceptSceneFixture.rootScreen,
    }))
    if (!state.hud || !state.root || Math.hypot(state.hud.x - state.root.x, state.hud.y - state.root.y) > 2)
      throw Error('Compass is detached from its actual scene anchor: ' + JSON.stringify(state))
  }
  await assertCompass()
  await page.screenshot({ path: 'reports/ui/scene-legacy-focus.png' })
  await page.getByRole('button', { name: 'Up one system', exact: true }).click()
  await page.waitForTimeout(1700)
  if ((await page.evaluate(() => window.conceptSceneFixture.focus.mode)) !== 'world')
    throw Error('Up failed to return to the overview')
  if (await page.locator('.compass-root').count())
    throw Error('A stale compass survived returning to an unselected overview')
  await clickLabel('Your knowledge space')
  await page.waitForTimeout(1700)
  await assertCompass()
  await page.screenshot({ path: 'reports/ui/scene-legacy-return.png' })
  await page.getByRole('button', { name: 'Toggle fly mode', exact: true }).focus()
  await page.keyboard.press('Enter')
  if ((await page.evaluate(() => window.conceptSceneFixture.mode)) !== 'fly')
    throw Error('Focused mode button did not activate with Enter')
  if (await page.getByRole('dialog').count()) throw Error('Enter on the mode button unexpectedly opened the reader')
  await page.keyboard.press('Alt+ArrowLeft')
  await page.waitForTimeout(1700)
  if ((await page.evaluate(() => window.conceptSceneFixture.mode)) === 'fly')
    throw Error('Back left Fly competing with camera restoration')
  if ((await page.evaluate(() => window.conceptSceneFixture.focus.mode)) !== 'world')
    throw Error('Back from Fly lost the return route')
  await page.keyboard.press('f')
  if ((await page.evaluate(() => window.conceptSceneFixture.mode)) !== 'fly')
    throw Error('Fly could not re-enter after returning to the overview')
  await page.keyboard.press('f')
  if (errors.length) throw Error(errors.join('\n'))
  console.log(
    'Scene checks passed: visible legacy system links, aligned compass after return, repeatable Fly toggles, fixed-position mouse look, nested navigation, exclusive windows, compact dock.'
  )
} catch (error) {
  await page.screenshot({ path: 'reports/ui/scene-failure.png' }).catch(() => {})
  throw error
} finally {
  clearTimeout(watchdog)
  await browser.close()
}
