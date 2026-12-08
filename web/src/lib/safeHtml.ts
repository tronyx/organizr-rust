// A small part of HTML that a page may show from a setting that a Co-Admin can change,
// such as the text of the page for a new password (D-237): links to web pages and e-mail
// addresses, bold, italic, paragraphs and line breaks. Everything else is left out, so
// nothing of the setting runs as code.

/** The elements that stay, each without attributes, but a link with its address. */
const KEPT = new Set(['A', 'B', 'STRONG', 'I', 'EM', 'P', 'BR']);

/** The elements that go with all they hold. The text of any other element stays. */
const DROPPED = new Set([
  'SCRIPT',
  'STYLE',
  'IFRAME',
  'FRAME',
  'FRAMESET',
  'OBJECT',
  'EMBED',
  'TEMPLATE',
  'NOSCRIPT',
  'NOEMBED',
  'NOFRAMES',
  'TEXTAREA',
  'TITLE',
  'XMP',
]);

/** The beginnings of the addresses that a link may have. */
const SCHEMES = ['https://', 'http://', 'mailto:'];

/** Whether a link may go to `href`: a web page or an e-mail address. */
function isSafeAddress(href: string): boolean {
  const address = href.trim().toLowerCase();
  return SCHEMES.some((scheme) => address.startsWith(scheme));
}

/** Copies the allowed part of `from` into `to`, which belongs to `target`. */
function copy(from: Node, to: Node, target: Document): void {
  for (const node of Array.from(from.childNodes)) {
    if (node.nodeType === Node.TEXT_NODE) {
      to.appendChild(target.createTextNode(node.textContent ?? ''));
      continue;
    }
    if (node.nodeType !== Node.ELEMENT_NODE) {
      continue;
    }
    const element = node as Element;
    const name = element.tagName.toUpperCase();
    if (DROPPED.has(name)) {
      continue;
    }
    const href = element.getAttribute('href') ?? '';
    const kept = KEPT.has(name) && (name !== 'A' || isSafeAddress(href));
    if (!kept) {
      copy(element, to, target);
      continue;
    }
    const clean = target.createElement(name.toLowerCase());
    if (name === 'A') {
      clean.setAttribute('href', href.trim());
      clean.setAttribute('target', '_blank');
      clean.setAttribute('rel', 'noopener noreferrer');
    }
    copy(element, clean, target);
    to.appendChild(clean);
  }
}

/**
 * The allowed part of `source`, as HTML. The source is read by the parser of the browser,
 * which runs nothing, and the result is built anew from the allowed elements only.
 */
export function safeHtml(source: string): string {
  const parsed = new DOMParser().parseFromString(source, 'text/html');
  const target = document.implementation.createHTMLDocument('');
  const container = target.createElement('div');
  copy(parsed.body, container, target);
  return container.innerHTML;
}
