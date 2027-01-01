// @vitest-environment jsdom
import { marked } from 'marked';
import { describe, expect, it, vi } from 'vitest';
import { renderMarkdown, replyHtml } from './markdown';

const dom = (markdown: string) => {
  const node = document.createElement('div');
  node.innerHTML = renderMarkdown(markdown);
  return node;
};

describe('a reply as HTML', () => {
  it('is parsed once for as long as the reply stands', () => {
    const parse = vi.spyOn(marked, 'parse');
    const body = { markdown: 'One **time**' };

    expect(replyHtml(body)).toBe(replyHtml(body));
    expect(parse).toHaveBeenCalledTimes(1);

    expect(replyHtml({ markdown: 'Two' })).toContain('Two');
    expect(parse).toHaveBeenCalledTimes(2);
    parse.mockRestore();
  });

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

  it('keeps the address of a web page only, however the link was written', () => {
    const node = dom(
      '[a](file:///etc/passwd) [b](ortzi://x) [c](mailto:someone@example.test) [d](/settings) ' +
        '[e](#top) <map><area href="ortzi://y"></map>' +
        '<svg><a xlink:href="ortzi://z"><text>f</text></a></svg>',
    );
    expect(node.innerHTML).not.toMatch(/href|ortzi:|file:|mailto:/);
    expect(node.textContent).toContain('a b c d e');
  });

  // The core says which pictures of the web are shown, and reads them itself.
  it('asks the web for nothing, and says what a picture is of', () => {
    const node = dom(
      '![the **board**](https://example.test/a.png) <img src="https://example.test/b.png" ' +
        'srcset="https://example.test/c.png 2x"><video poster="https://example.test/d.png">' +
        '<source src="https://example.test/e.mp4"></video>' +
        '<svg><image href="https://example.test/f.png"/></svg>\n\n' +
        '![a dot](data:image/gif;base64,R0lGODlhAQABAAAAACw=)',
    );
    expect(node.innerHTML).not.toContain('example.test');
    expect(node.textContent).toContain('the board');
    expect(node.querySelector('img[alt="a dot"]')?.getAttribute('src')).toMatch(/^data:/);
  });

  it('opens a link outside the app', () => {
    const link = dom('[docs](https://example.test/a)').querySelector('a')!;
    expect(link.getAttribute('target')).toBe('_blank');
    expect(link.getAttribute('rel')).toBe('noopener noreferrer');
  });
});
