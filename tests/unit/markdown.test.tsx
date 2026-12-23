import { cleanup, render } from '@testing-library/react'
import { afterEach, expect, it } from 'vitest'
import { Markdown } from '../../src/components/Markdown'

afterEach(cleanup)
it('never turns model output into active content', () => {
  const { container: c } = render(<Markdown text={'<script>window.x=1</script><img src=x onerror="window.x=1">\n\n[a](javascript:alert(1)) ![p](https://track.example/p.png)\n\n<iframe src="https://e.com"></iframe>'} />)
  expect(c.querySelector('script,img,iframe')).toBeNull()
  expect(c.querySelector('a')?.getAttribute('href') ?? '').not.toMatch(/javascript/)
  expect((window as unknown as { x?: number }).x).toBeUndefined()
})
it('groups headings into the card of the design', () => {
  const { container: c } = render(<Markdown text={'Intro\n\n### One\n\ntext\n\n#### Two\n\n- [x] done\n- [ ] open'} />)
  expect(c.querySelectorAll('.md-card > section')).toHaveLength(2)
  expect(c.querySelectorAll('[role=img][aria-label="done"]')).toHaveLength(1)
})
it('renders tables and highlighted code with a copy button', () => {
  const { container: c } = render(<Markdown text={'| a | b |\n|---|---|\n| 1 | 2 |\n\n```python\nprint("x")\n```'} />)
  expect(c.querySelectorAll('td')).toHaveLength(2)
  expect(c.querySelector('.hljs-string')?.textContent).toBe('"x"')
  expect(c.querySelector('.code-head button')).not.toBeNull()
})
