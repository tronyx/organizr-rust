import { describe, expect, it } from 'vitest';

import { safeHtml } from './safeHtml';

describe('safeHtml', () => {
  it('keeps text, and writes the special characters of HTML as text', () => {
    expect(safeHtml('Ask the Admin.')).toBe('Ask the Admin.');
    expect(safeHtml('1 < 2 & 3 > 2')).toBe('1 &lt; 2 &amp; 3 &gt; 2');
  });

  it('keeps bold, italic, paragraphs and line breaks', () => {
    expect(
      safeHtml(
        '<p>Ask <b>Robin</b>,<br>or <strong>Zoe</strong>.</p><p><i>Soon</i> <em>now</em></p>',
      ),
    ).toBe('<p>Ask <b>Robin</b>,<br>or <strong>Zoe</strong>.</p><p><i>Soon</i> <em>now</em></p>');
  });

  it('keeps a link to a web page or an e-mail address, which opens in a new window', () => {
    expect(safeHtml('<a href="https://example.com/help" title="x">Help</a>')).toBe(
      '<a href="https://example.com/help" target="_blank" rel="noopener noreferrer">Help</a>',
    );
    expect(safeHtml('<a href="mailto:admin@example.com">Mail</a>')).toBe(
      '<a href="mailto:admin@example.com" target="_blank" rel="noopener noreferrer">Mail</a>',
    );
  });

  it('keeps only the text of a link to any other address', () => {
    expect(safeHtml('<a href="javascript:alert(1)">Click</a>')).toBe('Click');
    expect(safeHtml('<a href=" JaVaScRiPt:alert(1)">Click</a>')).toBe('Click');
    expect(safeHtml('<a href="data:text/html,x">Click</a>')).toBe('Click');
    expect(safeHtml('<a>Click</a>')).toBe('Click');
  });

  it('drops scripts, styles and frames with what they hold', () => {
    expect(safeHtml('Hi<script>alert(1)</script>')).toBe('Hi');
    expect(safeHtml('Hi<style>body{display:none}</style>')).toBe('Hi');
    expect(safeHtml('Hi<iframe src="https://example.com"></iframe>')).toBe('Hi');
    expect(safeHtml('Hi<template><b>x</b></template>')).toBe('Hi');
  });

  it('drops every attribute but the address of a link', () => {
    expect(safeHtml('<b onclick="alert(1)" style="color:red" class="x">Bold</b>')).toBe(
      '<b>Bold</b>',
    );
    expect(safeHtml('<img src="x" onerror="alert(1)">Text')).toBe('Text');
  });

  it('keeps the text of other elements, without the element', () => {
    expect(safeHtml('<div><span style="color:red">Ask <u>Robin</u></span></div>')).toBe(
      'Ask Robin',
    );
    expect(safeHtml('<h1>Title</h1>')).toBe('Title');
  });

  it('cannot be tricked by markup that a second parse would read differently', () => {
    const once = safeHtml('<svg><style><img src=x onerror=alert(1)></style></svg>');
    expect(once).not.toContain('<img');
    expect(safeHtml(once)).toBe(once);
  });
});
