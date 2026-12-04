<script lang="ts" module>
  import type { BookmarkLayout, BookmarkTarget } from '../lib/bookmarks';

  export interface BookmarkTile {
    /** The id of the bookmark, for the page that shows it inside Organizr. */
    id?: number;
    name: string;
    url: string;
    image: string;
    text_color: string;
    border_color: string;
    dark_color: string;
    light_color: string;
    /** Where the bookmark opens. Without it, in a new browser tab, as in PHP. */
    target?: BookmarkTarget;
  }

  export interface BookmarkCategory {
    category: string;
    tabs: BookmarkTile[];
  }
</script>

<script lang="ts">
  // The bookmarks of the bookmark plugin as colored tiles, in their categories. The page
  // of the plugin and the Bookmarks item of the homepage show them. The setting
  // `BOOKMARK-layout` puts the categories one under the other, each a row of tiles, or side
  // by side, each a column of tiles (D-226).
  import { bookmarkLinkOf } from '../lib/bookmarks';
  import Picture from './Picture.svelte';

  let { categories, layout = 'rows' }: { categories: BookmarkCategory[]; layout?: BookmarkLayout } =
    $props();

  const columns = $derived(layout === 'columns');
</script>

<div class={['org-bookmarks', columns ? 'org-bookmarks-columns' : 'org-bookmarks-rows']}>
  {#each categories as category (category.category)}
    <section class="org-bookmark-category" aria-label={category.category}>
      <h2 class="mb-2 text-lg font-semibold">{category.category}</h2>
      <ul
        class={[
          'org-bookmark-tiles grid gap-2',
          !columns && 'sm:grid-cols-2 lg:grid-cols-4 xl:grid-cols-6',
        ]}
      >
        {#each category.tabs as tile (tile.name)}
          {@const link = bookmarkLinkOf(tile)}
          <li>
            <a
              class="flex items-center gap-2 rounded border p-2 no-underline hover:brightness-110"
              href={link.href}
              target={link.target}
              rel={link.rel}
              style:border-color={tile.border_color}
              style:background="linear-gradient(90deg, {tile.dark_color} 0%, {tile.light_color} 70%,
              {tile.dark_color} 100%)"
              style:color={tile.text_color}
            >
              <Picture image={tile.image} name={tile.name} />
              <span class="truncate font-medium">{tile.name}</span>
            </a>
          </li>
        {/each}
      </ul>
    </section>
  {/each}
</div>
