// @vitest-environment jsdom
import { describe, expect, it } from 'vitest';
import { renderMarkdown } from './markdown';

const dom = (markdown: string) => {
  const node = document.createElement('div');
  node.innerHTML = renderMarkdown(markdown);
  return node;
};

describe('a reply as HTML', () => {
  it('renders lists and fenced code', () => {
    const node = dom('Plan:\n\n- one\n- two\n\n```http\nGET /mer\n```');
    expect([...node.querySelectorAll('li')].map((li) => li.textContent)).toEqual(['one', 'two']);
    expect(node.querySelector('pre code')?.textContent).toBe('GET /mer\n');
  });

  it('carries nothing that runs, styles the app or collects input', () => {
    const node = dom(
      '<script>alert(1)</script><img src="x" onerror="alert(1)">' +
        '<form action="https://example.test"><input name="a"></form>' +
        '<style>body{display:none}</style><p style="position:fixed">hi</p>' +
        '[go](javascript:alert(1))',
    );
    expect(node.querySelector('script, form, style, [onerror], [style]')).toBeNull();
    expect(node.querySelector('a')?.getAttribute('href') ?? null).toBeNull();
  });

  it('opens a link outside the app', () => {
    const link = dom('[docs](https://example.test/a)').querySelector('a')!;
    expect(link.getAttribute('target')).toBe('_blank');
    expect(link.getAttribute('rel')).toBe('noopener noreferrer');
  });
});
