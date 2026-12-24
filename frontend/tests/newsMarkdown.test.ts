import assert from 'node:assert/strict'
import test from 'node:test'
import { isSafeHttpUrl, parseNewsInline, parseNewsMarkdown } from '../src/lib/newsMarkdown.ts'

test('isSafeHttpUrl allows http/https and rejects unsafe schemes', () => {
  assert.equal(isSafeHttpUrl('https://oasisaero.ru'), true)
  assert.equal(isSafeHttpUrl('http://localhost:8080/news'), true)
  assert.equal(isSafeHttpUrl('javascript:alert(1)'), false)
  assert.equal(isSafeHttpUrl('data:text/html,hi'), false)
  assert.equal(isSafeHttpUrl('https://example.com/" onclick="x'), false)
})

test('parseNewsInline parses bold, italic, underline, strike, spoiler, code, and links', () => {
  const nodes = parseNewsInline('**bold** *it* __u__ ~~s~~ ||sp|| `c` [Oasis](https://oasisaero.ru)')
  const types = nodes.map((n) => n.type)
  assert.equal(types.includes('bold'), true)
  assert.equal(types.includes('italic'), true)
  assert.equal(types.includes('underline'), true)
  assert.equal(types.includes('strike'), true)
  assert.equal(types.includes('spoiler'), true)
  assert.equal(types.includes('code'), true)
  assert.equal(types.includes('link'), true)
  const link = nodes.find((n) => n.type === 'link')
  assert.equal(link?.type === 'link' ? link.href : '', 'https://oasisaero.ru')
})

test('parseNewsInline degrades unsafe links to plain text', () => {
  const nodes = parseNewsInline('[click](javascript:alert(1))')
  assert.equal(nodes.some((n) => n.type === 'link'), false)
  assert.equal(nodes[0]?.type, 'text')
})

test('parseNewsMarkdown parses headings, quote, lists, codeblock, hr, and paragraph', () => {
  const md = [
    '# Title',
    '',
    'Hello **world**',
    '',
    '> Quote line 1',
    '> Quote line 2',
    '',
    '- One',
    '- Two',
    '',
    '1. First',
    '2. Second',
    '',
    '```rs',
    'fn main() {}',
    '```',
    '',
    '---',
  ].join('\n')

  const blocks = parseNewsMarkdown(md)
  assert.deepEqual(
    blocks.map((b) => b.type),
    ['heading', 'paragraph', 'quote', 'ul', 'ol', 'codeblock', 'hr'],
  )
})

test('surplus asterisks after an emphasised word never reach the reader', () => {
  const text = (nodes: ReturnType<typeof parseNewsInline>): string =>
    nodes.map((node) => ('value' in node ? node.value : 'children' in node ? text(node.children) : node.label)).join('')
  assert.equal(text(parseNewsInline('*Discord*** и *Telegram***.')), 'Discord и Telegram.')
  assert.equal(text(parseNewsInline('**bold***')), 'bold')
  assert.deepEqual(parseNewsInline('***both***'), [
    { type: 'bold', children: [{ type: 'italic', children: [{ type: 'text', value: 'both' }] }] },
  ])
  assert.equal(text(parseNewsInline('*a* **b** 2 * 3')), 'a b 2 * 3')
})
