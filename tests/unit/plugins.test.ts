import { describe, expect, it } from 'vitest'
import { AppKernel } from '@/core/kernel'
describe('plugin registration', () => {
  it('does not publish registrations from failed setup', async () => {
    const kernel = new AppKernel()
    await expect(
      kernel.install({
        id: 'failed',
        name: 'Failed',
        themes: [{ id: 'broken', name: 'Broken', description: '', vars: {} }],
        setup: () => {
          throw new Error('setup failed')
        },
      })
    ).rejects.toThrow('setup failed')
    expect(kernel.hasTheme('broken')).toBe(false)
    await kernel.install({
      id: 'failed',
      name: 'Retry',
      themes: [{ id: 'working', name: 'Working', description: '', vars: {} }],
    })
    expect(kernel.hasTheme('working')).toBe(true)
  })
  it('requires dependencies before setup', async () => {
    const kernel = new AppKernel()
    await expect(kernel.install({ id: 'tool', name: 'Tool', requires: ['missing'] })).rejects.toThrow(
      'requires missing'
    )
  })
})
