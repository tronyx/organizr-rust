# 🔖 The bookmark plugin

[← All documentation](README.md)

The bookmark plugin gives Organizr a page of links: colored tiles, sorted into categories. Use it for the sites you open often that don't need a tab of their own.

Bookmarks are different from tabs. A tab opens an application inside Organizr. A bookmark opens its address in a new browser tab, unless you choose another place for it (see [Where a bookmark opens](#-where-a-bookmark-opens)).

## 🔌 Switch it on

Every built-in plugin starts switched off. You switch one on from its card:

1. Log in as an Admin or a Co-Admin.
2. Open **Settings › Plugins › Inactive**. Each plugin has a card with its picture and name.
3. Point at the card **Bookmark**, and select the plug button. The card moves to **Active**.
4. Open **Settings › Plugins › Active**, point at the card **Bookmark**, and select the panel button. The window **Bookmark Settings** opens.

The settings window of a plugin is wide: on a larger screen it takes most of the width, as in PHP Organizr, so long tables fit. On a phone it keeps the usual width of a window.

![Settings › Plugins › Inactive, the pointer on a plugin card showing its plug button](images/plugin-card-buttons.png)

| Button | Where | What it does |
|---|---|---|
| 🔌 Plug | On a card on **Inactive** | Switches the plugin on |
| 🎛️ Panel | On a card on **Active** | Opens the plugin's settings |
| ⏻ Power | On a card on **Active** | Switches the plugin off |

The other plugin pages link back here for these steps.

## ⚙️ Settings

The window **Bookmark Settings** has one setting at the top, **Layout**, and under it the editor for your categories and bookmarks.

While the plugin is on, the same editor is also a page of its own: **Settings › Tab Editor › Bookmarks**. It's the quicker way in. PHP Organizr has two pages there, **Bookmark Tabs** and **Bookmark Categories**; here both are on one page.

| Setting | What it means |
|---|---|
| Layout | **Categories as rows** (the default): the categories stand one under the other, and the tiles of each category sit side by side. **Categories as columns**: the categories stand side by side, and the tiles of each category sit one under the other. On a narrow screen there are fewer columns, down to one. Select **Save** after you change it |

The layout counts for the **Bookmarks** page and for the homepage item **Bookmarks**. PHP Organizr only has rows.

| Field of a bookmark | What it means |
|---|---|
| Name | The text on the tile. Two bookmarks can't share a name |
| Address | The address that the tile opens |
| Opens | Where the address opens. See [Where a bookmark opens](#-where-a-bookmark-opens) |
| Picture | A picture or an icon, as for a tab |
| Category | The heading the tile sits under |
| For the group, and groups with more access | The group with the least access that sees the bookmark |
| Color of the tile | The page draws the tile in shades of this color |
| Color of the name | The color of the text on the tile |
| Show the bookmark on the page | Switched off, the bookmark stays in the editor only |

## 🚀 Use it

1. Open **Settings › Tab Editor › Bookmarks**, or the window **Bookmark Settings** (see [Switch it on](#-switch-it-on)).
2. Type the name of a category, and select **Add a category**. You need at least one category: **Add a bookmark** stays grayed out until you have one.
3. Select **Add a bookmark**, fill in the form, and select **Save**.
4. Select **Make the tab Bookmarks**. Your menu now has a tab **Bookmarks** that shows the page.

The homepage can show your bookmarks too: switch on the homepage item **Bookmarks** (see [Bookmarks on the homepage](homepage.md#-bookmarks)).

### 🪟 Where a bookmark opens

Each bookmark has the field **Opens**:

| Choice | What happens when you select the tile |
|---|---|
| In a new browser tab | The address opens in a new browser tab. Organizr stays open. This is the default, and what PHP Organizr always does |
| In the same browser tab | The address replaces Organizr in the browser tab. Use the browser's Back button to return |
| Inside Organizr | The address opens in the main area of Organizr, the way a tab of the type iFrame opens. The menu stays. Use the browser's Back button, or the menu, to return |

Inside Organizr works only for a site that lets other sites show it in a frame. If you see an empty page or an error, the site refuses frames: choose one of the other two places for it.

A bookmark that opens inside Organizr has an address of its own in Organizr, for example `#/bookmark/12`. Only a person who sees the bookmark on the **Bookmarks** page can open it there.

Bookmarks from PHP Organizr, and bookmarks added through the API without the field, open in a new browser tab.

### ↕️ Sort them

Each category and each bookmark has a grip with three dots in front of it. Drag the grip to another place, and drop it: the new order is saved at once. From the keyboard, select the grip and press Up or Down to move it one place. The page of the bookmarks shows the categories, and the bookmarks in each category, in this order.

### 🗂️ Categories

- One category is always the default. A new bookmark joins it when you pick no other category.
- Your first category is the default. To change it, select **default** next to another category.
- When you delete the default category, the category with the lowest number becomes the default.
- When you delete a category, its bookmarks stay, but the page hides them until you give them another category.
- A new category never takes the number of a deleted category whose bookmarks are still hidden, so those bookmarks stay hidden. To bring them back, change each bookmark to another category, or create a category with that old number on purpose through the API, with `category_id` in `POST /plugins/bookmark/categories` (D-248).

## 👤 Who can use it

| Who | Can do |
|---|---|
| Admin, Co-Admin | Add, change, sort and delete bookmarks and categories |
| Anyone who sees the **Bookmarks** tab | Open the page. Set who sees the tab in **Settings › Tab Editor › Tabs**, as for any tab |

On the page, each user sees the bookmarks of their own group and of groups with less access. A category with no bookmark for that user doesn't show.

## 🩺 Troubleshooting

| Problem | Why, and what to do |
|---|---|
| **Add a bookmark** is grayed out | You have no category yet. Add one first |
| A bookmark is missing from the page | Check **Show the bookmark on the page**, its group, and that its category still exists |
| A bookmark that opens inside Organizr shows an empty page | The site doesn't allow frames. Set **Opens** to a new or the same browser tab |
| The menu has no **Bookmarks** tab | Select **Make the tab Bookmarks** in **Bookmark Settings** |
| No panel button on the card | The plugin is still on **Inactive**. Switch it on first |
| **Tab Editor** has no page **Bookmarks** | The plugin is off. Switch it on first |

## 📚 Details

### 🔗 The routes

The plugin's routes live under `/api/v2/plugins/bookmark`. All but the first need an Admin or a Co-Admin.

| Route | What it does |
|---|---|
| `GET page` | The bookmarks the caller sees, in their categories, and the layout (`rows` or `columns`) |
| `GET tabs`, `GET categories` | Every bookmark, every category, and the groups |
| `GET tabs/{id}` | One bookmark, for a caller of its group |
| `POST tabs`, `PUT tabs/{id}`, `DELETE tabs/{id}` | Add, change and delete a bookmark |
| `PUT tabs` | New order for bookmarks: a list of `id` and `order` |
| `POST categories`, `PUT categories/{id}`, `DELETE categories/{id}` | Add, change and delete a category |
| `PUT categories` | New order for categories |
| `GET setup/tab` | Make the **Bookmarks** tab of the menu |
| `GET setup/category` | Make the category "Unsorted" when there is no category |

A bookmark in the API has a field `target`: `new-tab`, `same-tab` or `organizr`. PHP Organizr has no such field. When `POST tabs` doesn't send it, or sends an empty text, the bookmark opens in a new browser tab, and `PUT tabs/{id}` without it keeps the place. Any other text is refused with `Tab target is not valid`.

The layout is the setting `BOOKMARK-layout`, `rows` or `columns`. Change it in **Bookmark Settings**, or with `PUT /api/v2/config`.

### 🐘 Bookmarks from PHP Organizr

An import brings your bookmarks and categories along with their ids. [Importing](importing.md) says what the import repairs on the way, for example two bookmarks with the same name.

After the import, the tab that showed the bookmark page in PHP Organizr shows it here too.
