import fs from 'node:fs/promises'
import { pathToFileURL } from 'node:url'
// Use an installed Playwright module or the explicit bundled test runtime.
const playwright = await import(
  process.env.CONCEPT_PLAYWRIGHT_MODULE ? pathToFileURL(process.env.CONCEPT_PLAYWRIGHT_MODULE).href : 'playwright'
)
const browser = await playwright.chromium.launch({
  headless: true,
  ...(process.env.CONCEPT_BROWSER_CHANNEL ? { channel: process.env.CONCEPT_BROWSER_CHANNEL } : {}),
})
const watchdog = setTimeout(() => {
  console.error('Fixture timeout')
  void browser.close().finally(() => process.exit(1))
}, 45000)
try {
  const page = await browser.newPage({ viewport: { width: 1366, height: 768 } })
  page.setDefaultTimeout(10000)
  const errors = []
  page.on('pageerror', error => {
    errors.push(error.message)
    console.error('Fixture runtime:', error.message)
  })
  page.on('console', message => {
    if (message.type() === 'error') console.error('Fixture console:', message.text())
  })
  await page.route('https://concept.test/**', route =>
    route.fulfill({
      contentType: 'text/html',
      body: '<!doctype html><html><head><meta charset="utf-8"></head><body><div id="app"></div></body></html>',
    })
  )
  await page.goto('https://concept.test/')
  const css = (await fs.readdir('.cache/ui-harness')).find(name => name.endsWith('.css'))
  await page.addStyleTag({ content: await fs.readFile('.cache/ui-harness/' + css, 'utf8') })
  await page.addStyleTag({
    content:
      '.fixture-space{height:100vh;background:radial-gradient(ellipse at 30% 45%,#17213e 0%,#070a12 65%)}.test-controls{position:fixed;top:16px;left:16px;display:flex;gap:12px}.test-controls button{padding:8px;border:1px solid #29364a;border-radius:4px;color:#a5b2c6}',
  })
  await page.addScriptTag({ content: await fs.readFile('.cache/ui-harness/fixture.js', 'utf8') })
  console.log('Fixture mounted')
  await page.getByRole('button', { name: 'Read fixture', exact: true }).click()
  console.log('Reader opened')
  await page.getByRole('heading', { name: 'A world of connections' }).waitFor()
  console.log('Reader content verified')
  await fs.mkdir('reports/ui', { recursive: true })
  await page.screenshot({ path: 'reports/ui/reader-1366.png' })
  await page.getByRole('button', { name: 'Next page', exact: true }).click()
  await page.getByRole('heading', { name: 'Look for the pattern' }).waitFor()
  await page.keyboard.press('Escape')
  await page.getByRole('button', { name: 'Edit fixture', exact: true }).click()
  console.log('Editor opened')
  await page.screenshot({ path: 'reports/ui/editor-initial.png' })
  await page.getByRole('textbox', { name: 'Title', exact: true }).fill('A recovered draft')
  await page.waitForTimeout(900)
  await page.keyboard.press('Escape')
  await page.getByRole('button', { name: 'Keep draft', exact: true }).click()
  await page.getByRole('button', { name: 'Refresh fixture data', exact: true }).click()
  await page.getByRole('button', { name: 'Edit fixture', exact: true }).click()
  if ((await page.getByRole('textbox', { name: 'Title', exact: true }).inputValue()) !== 'A recovered draft')
    throw new Error('Editor recovery replaced the draft')
  await page.keyboard.press('Control+s')
  await page.getByRole('status').filter({ hasText: 'Saved.' }).waitFor()
  await page.screenshot({ path: 'reports/ui/editor-1366.png' })
  await page.keyboard.press('Escape')
  await page.getByRole('button', { name: 'Read fixture', exact: true }).click()
  await page.setViewportSize({ width: 800, height: 600 })
  await page.screenshot({ path: 'reports/ui/reader-800.png' })
  const overflow = await page.locator('[role="dialog"]').evaluate(el => el.scrollWidth > el.clientWidth)
  if (overflow) throw new Error('Reader horizontally overflows at 800px')
  if (errors.length) throw new Error(errors.join('\n'))
  console.log(
    'Headless fixture checks passed: reader pages, modal keyboard flow, draft recovery, save, compact layout.'
  )
} finally {
  clearTimeout(watchdog)
  await browser.close()
}
