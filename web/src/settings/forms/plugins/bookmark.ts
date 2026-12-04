// The settings of the plugin Bookmark (D-226). PHP has none but its switch; the editor of
// the bookmarks stands under this form.

import type { FormPage } from '../../model';

export const BOOKMARK_PLUGIN: FormPage = {
  id: 'plugin-bookmark',
  title: 'Bookmark',
  sections: [
    {
      id: 'options',
      title: 'Options',
      entries: [
        {
          key: 'BOOKMARK-layout',
          kind: 'select',
          label: 'Layout',
          help: 'How the Bookmarks page and the Bookmarks item of the homepage show the categories: one under the other, or side by side',
          choices: [
            { label: 'Categories as rows', value: 'rows' },
            { label: 'Categories as columns', value: 'columns' },
          ],
        },
      ],
    },
  ],
};
