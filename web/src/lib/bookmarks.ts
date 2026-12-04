// Where the tiles of the bookmark plugin open their addresses (D-226).

/** Where a bookmark opens: a new browser tab (as in PHP), the tab of Organizr, or inside it. */
export type BookmarkTarget = 'new-tab' | 'same-tab' | 'organizr';

/** How the page lays out the categories: one under the other, or side by side. */
export type BookmarkLayout = 'rows' | 'columns';

/** The choices of the editor, in its order. */
export const BOOKMARK_TARGETS: { value: BookmarkTarget; label: string }[] = [
  { value: 'new-tab', label: 'In a new browser tab' },
  { value: 'same-tab', label: 'In the same browser tab' },
  { value: 'organizr', label: 'Inside Organizr' },
];

/** The address of a bookmark, when it is one that a browser opens as a link. */
export function bookmarkLink(url: string): string | undefined {
  return /^(https?:)?\/\//.test(url) || url.startsWith('/') ? url : undefined;
}

/** The part of the address from the `#` on that shows a bookmark inside Organizr. */
export function bookmarkHash(id: number): string {
  return `#/bookmark/${id}`;
}

/** What a link to a bookmark needs: its address, and the window it opens in. */
export interface BookmarkLinkAttributes {
  href: string | undefined;
  target: '_blank' | '_self' | undefined;
  rel: string | undefined;
}

/**
 * The attributes of the link of a tile. A bookmark that opens inside Organizr links to its
 * page of the interface, which shows the address in a frame; one that opens in the same
 * tab takes the place of Organizr. An address that a browser does not open as a link, such
 * as one that runs a script, gives no link at all.
 */
export function bookmarkLinkOf(tile: {
  id?: number;
  url: string;
  target?: BookmarkTarget;
}): BookmarkLinkAttributes {
  const href = bookmarkLink(tile.url);
  if (href === undefined) {
    return { href: undefined, target: undefined, rel: undefined };
  }
  if (tile.target === 'organizr' && tile.id !== undefined) {
    return { href: bookmarkHash(tile.id), target: undefined, rel: undefined };
  }
  if (tile.target === 'same-tab') {
    return { href, target: '_self', rel: 'noreferrer' };
  }
  return { href, target: '_blank', rel: 'noopener noreferrer' };
}
