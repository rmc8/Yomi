<p align="center">
  <img src="assets/yomi.png" width="96" alt="Yomi logo">
</p>

<h1 align="center">Yomi</h1>

<p align="center">A desktop reader and editor for Standard.site on the AT Protocol.</p>

Yomi is a Tauri desktop app built with Rust and SvelteKit. It reads Standard.site documents from the AT Protocol network, caches them in a local SQLite database, and writes new or updated articles back to your PDS. It also supports Mochott articles and publications, alongside other long-form content formats found in Standard.site records.

## Features

### Reader

- Follow, Discover, Unread, and Bookmarked feeds with language filtering and local full-text search.
- Global discover and search through public indexes: Microcosm UFOs, Standard Reader AppView, and pub-search.
- Author pages with publications, subscriptions, recent Bluesky posts, source filters, date filters, and pagination.
- Article reading view with table of contents, in-article search, tags, cover images, and scroll progress.
- Body extraction for external sites through Readability and HTML sanitization, with SSRF checks against local and private hosts.
- Rendering for Standard.site Markdown plus rich content records: Leaflet, PCKT, Offprint, Logue, SkyPress, and Lemma.
- Mochott article rendering, including conversion from TipTap JSON.
- Link cards using Open Graph metadata, lazy image caching, print/PDF output, and original-site links.
- Read, bookmark, and scroll-position sync back to the active account's PDS.

### Editor

- Local drafts stored in SQLite, with draft history and version restore.
- Block editor built on TipTap, Markdown editor built on CodeMirror, and rendered preview mode.
- Slash commands for headings, lists, tasks, quotes, code blocks, tables, images, links, link cards, and dividers.
- Drag-and-drop image uploads in both editors, uploaded as PDS blobs.
- Metadata fields for title, slug, tags, description, cover image, and publish date.
- Delivery to Standard.site publications and Mochott profiles.
- Create new Standard.site publications from the editor.
- Optional Mochott mirroring for Standard.site articles, with automatic mirroring for Mochott-hosted publications.
- Publish checklists and remote update/delete support for editable documents.

### Accounts and sync

- Sign in with AT Protocol OAuth 2.1 (native loopback flow with DPoP) or an app password.
- Multiple accounts with account switching and logout.
- Sessions are stored in the operating system keychain, with a user-only fallback file when keychain access is unavailable.
- Background sync every 10 minutes, tray unread count, and desktop notifications when new articles arrive while the app is in the background.
- Mute accounts, hide content by label, and blur or hide sensitive labels.

### Settings and data portability

- Light, dark, and system themes with accent color, reading font, and font size controls.
- Seven interface languages: Japanese, English, Korean, Spanish, Portuguese, French, and German.
- Export local data as Markdown ZIP or JSON.
- Import Markdown folders, WordPress WXR, RSS, Atom, and WhiteWind entries.
- Clean up unused remote image records after image edits.

> [!NOTE]
> The schedule field sets the article's published timestamp and publishes immediately. Scheduled publishing is not supported yet, and the UI shows a notice when a date is set.

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `/` | Focus search |
| `r` | Open a random article |
| `g` | Discover tab |
| `f` | Following tab |
| `u` | Unread tab |
| `b` | Bookmarked tab |
| `Esc` | Return to the list |
| `?` | Show shortcut help |
| `Ctrl/Cmd+S` | Save draft in the editor |
| `Ctrl/Cmd+Enter` | Open publish confirmation in the editor |

## How it works

Yomi runs as a Tauri desktop app. The SvelteKit frontend calls Rust commands over Tauri IPC; Rust handles AT Protocol requests, SQLite storage, content parsing, image caching, and desktop integration.

- Published articles live on the author's PDS. Yomi writes `site.standard.document`, `site.standard.publication`, `site.standard.graph.subscription`, `site.mochott.article`, and related records through `com.atproto.repo.*`.
- Yomi-specific records (`app.yomi.reading`, `app.yomi.image`) are defined in `backend/lexicons/` and validated before being written to the PDS.
- Discover and search read public indexes; local search uses SQLite FTS5 with a trigram tokenizer.
- External article bodies are fetched with Readability, sanitized with ammonia, and stored in the local document cache.
- Local data lives in the Tauri app data directory (`yomi.db`). Sessions use the OS keychain; cached images use the app cache directory.

Public services used for discovery and profiles:

- `ufos-api.microcosm.blue` for recent `site.standard.document` records
- `standard-reader.app` for Standard Reader search
- `pub-search.waow.tech` for global keyword search
- `public.api.bsky.app` for Bluesky actor search, profiles, and posts
- Author PDS endpoints for repositories and blobs

## Project layout

```text
 backend/    Tauri 2 application, Rust commands, AT Protocol client, SQLite storage
  lexicons/          Lexicon schemas for Yomi-specific records
  src/atproto/      record fetching, identity resolution, discovery, search
  src/auth/         OAuth, app-password sessions, PDS writes
  src/commands/     Tauri command handlers
  src/db/           SQLite schema and queries
  src/richcontent/  Leaflet, PCKT, Offprint, Logue, SkyPress, Lemma renderers
  src/mochott/      Mochott Markdown and TipTap conversion
  src/reader/       Readability extraction and link previews
  src/transfer.rs   export/import formats
  src/delivery.rs   Standard.site and Mochott delivery targets
  src/desktop.rs    tray, notifications, window state
frontend/   SvelteKit UI with Svelte 5 runes, Tailwind CSS, and shadcn-svelte
assets/     App logo and icons
```

## Development

### Requirements

- Node.js and pnpm
- Rust stable toolchain
- Tauri 2 platform prerequisites for your OS (build tools, WebView2 on Windows, WebKitGTK on Linux)
- macOS, Windows, or Linux desktop environment

### Setup

```bash
pnpm install
pnpm tauri:dev
```

`pnpm tauri:dev` starts the Vite dev server and the desktop app. The frontend alone can be served with `pnpm dev` on `http://localhost:1420`, but Tauri commands and desktop APIs require the desktop app.

### Checks and builds

```bash
pnpm check
pnpm build
pnpm tauri:build
```

Backend tests:

```bash
cd backend
cargo test
```

The Tauri bundle configuration targets NSIS and MSI on Windows, DEB and AppImage on Linux, and DMG on macOS. The app version and bundle metadata are in `backend/tauri.conf.json`.

## Support

If Yomi is useful to you, you can support its development:

- [GitHub Sponsors](https://github.com/sponsors/rmc8)
- [Buy Me a Coffee](https://buymeacoffee.com/rmc8)
- [OFUSE](https://ofuse.me/rmc8)

## Configuration

`.env` is ignored by Git. `.example.env` contains optional test-account placeholders (`YOMI_TEST_HANDLE` and `YOMI_TEST_APP_PASSWORD`). Normal app use does not require environment variables; accounts are added from the in-app login dialog.
