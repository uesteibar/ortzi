import { describe, expect, it } from 'vitest';
import { splitAddresses } from './address';

const found = (text: string) => splitAddresses(text).filter((_, i) => i % 2);

describe('the web addresses in his words', () => {
  it.each([
    ['see https://example.org/a/b/1', ['https://example.org/a/b/1']],
    ['(HTTP://example.org), then http://example.org/x.', ['HTTP://example.org', 'http://example.org/x']],
    ['https://example.org/wiki/A_(b) and [https://example.org]', ['https://example.org/wiki/A_(b)', 'https://example.org']],
    ['"https://example.org/?q=1&r=2"?', ['https://example.org/?q=1&r=2']],
    ['ftp://example.org file:///etc javascript:alert(1) https:// www.example.org', []],
  ])('in %s', (text, addresses) => {
    expect(found(text)).toEqual(addresses);
  });

  it('keeps every character of the text', () => {
    const text = 'a (https://example.org/x), b\nc';
    expect(splitAddresses(text).join('')).toBe(text);
  });
});
