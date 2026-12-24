<p align="center">
  <img src="assets/yomi.png" width="96" alt="Yomi ロゴ">
</p>

<h1 align="center">Yomi</h1>

<p align="center">AT Protocol上のStandard.siteを読むためのデスクトップリーダー兼エディタ。</p>

YomiはRustとSvelteKitで作られたTauriのデスクトップアプリです。AT Protocolネットワーク上のStandard.siteドキュメントを読み、ローカルのSQLiteデータベースにキャッシュし、新規作成または更新した記事をPDSへ書き戻します。Mochottの記事とPublicationにも対応しており、Standard.siteレコードで使われるほかの長文コンテンツ形式も扱えます。

## 機能

### リーダー

- フォロー、グローバル、未読、ブックマークの各フィードを表示し、言語で絞り込めます。ローカル全文検索にも対応しています。
- Microcosm UFOs、Standard Reader AppView、pub-searchの公開インデックスから、グローバルの新着記事を取得し、検索します。
- 著者ページでPublication、購読、最近のBluesky投稿を表示し、配信元と日付で絞り込めます。ページ送りにも対応しています。
- 記事の閲覧画面には目次、記事内検索、タグ、カバー画像、スクロール位置の表示があります。
- 外部サイトの本文はReadabilityで抽出し、HTMLをサニタイズして表示します。ローカルホストやプライベートアドレスへのアクセスはSSRF対策で拒否します。
- Standard.siteのMarkdownに加え、Leaflet、PCKT、Offprint、Logue、SkyPress、Lemmaのリッチコンテンツレコードを表示できます。
- Mochott記事を表示でき、TipTap JSONからの変換にも対応しています。
- Open Graphメタデータを使ったリンクカード、画像の遅延キャッシュ、印刷とPDF出力、元サイトへのリンクがあります。
- 既読状態、ブックマーク、スクロール位置を、現在のアカウントのPDSへ同期します。

### エディタ

- ローカルの下書きをSQLiteに保存し、下書き履歴とバージョンの復元を使えます。
- TipTapを使ったブロックエディタ、CodeMirrorを使ったMarkdownエディタ、レンダリング結果のプレビューモードがあります。
- スラッシュコマンドで、見出し、リスト、タスク、引用、コードブロック、表、画像、リンク、リンクカード、区切り線を挿入できます。
- どちらのエディタでも画像をドラッグ&ドロップでアップロードでき、PDSのBLOBとして保存します。
- タイトル、スラッグ、タグ、説明、カバー画像、公開日時を設定できます。
- Standard.siteのPublicationとMochottプロフィールを配信先にできます。
- エディタから新しいStandard.site Publicationを作成できます。
- Standard.siteの記事をMochottへ任意でミラーリングできます。MochottをホストにするPublicationでは自動でミラーリングします。
- 公開前チェックリストと、編集可能な記事のリモート更新・削除に対応しています。

### アカウントと同期

- AT Protocol OAuth 2.1（DPoPを使うネイティブループバックフロー）またはアプリパスワードでログインできます。
- 複数のアカウントを切り替えられ、ログアウトもできます。
- セッションはOSのキーチェーンに保存します。キーチェーンを利用できない場合は、ユーザー専用のフォールバックファイルに保存します。
- 10分ごとにバックグラウンド同期し、トレイに未読数を表示します。アプリがバックグラウンドにあり、その間に新着記事が届いた場合はデスクトップ通知を表示します。
- アカウントをミュートしたり、ラベルでコンテンツを隠したり、センシティブラベルをぼかしたり非表示にしたりできます。

### 設定とデータの持ち出し

- ライト、ダーク、システムのテーマを選べ、アクセントカラー、読書用フォント、文字サイズを変更できます。
- 表示言語は日本語、英語、韓国語、スペイン語、ポルトガル語、フランス語、ドイツ語の7つです。
- ローカルデータをMarkdown ZIPまたはJSONで書き出せます。
- Markdownフォルダ、WordPress WXR、RSS、Atom、WhiteWindの記事を取り込めます。
- 画像を編集したあと、使われなくなったリモート画像レコードを削除できます。

> [!NOTE]
> 予約投稿の日時欄は記事の公開日時を設定し、その場で公開します。予約投稿にはまだ対応しておらず、日時を設定するとUIに注意が表示されます。

## キーボードショートカット

| ショートカット | 動作 |
| --- | --- |
| `/` | 検索にフォーカスする |
| `r` | ランダムな記事を開く |
| `g` | グローバルタブを開く |
| `f` | フォロータブを開く |
| `u` | 未読タブを開く |
| `b` | ブックマークタブを開く |
| `Esc` | 一覧に戻る |
| `?` | ショートカットのヘルプを表示する |
| `Ctrl/Cmd+S` | エディタの下書きを保存する |
| `Ctrl/Cmd+Enter` | エディタで公開確認を開く |

## 仕組み

YomiはTauriのデスクトップアプリとして動作します。SvelteKitのフロントエンドがTauri IPC経由でRustのコマンドを呼び出し、Rust側がAT Protocolへのリクエスト、SQLiteへの保存、コンテンツの解析、画像キャッシュ、デスクトップ連携を担当します。

- 公開済み記事は著者のPDSにあります。Yomiは `site.standard.document`、`site.standard.publication`、`site.standard.graph.subscription`、`site.mochott.article` などのレコードを `com.atproto.repo.*` 経由で書き込みます。
- Yomi独自のレコード（`app.yomi.reading`、`app.yomi.image`）は `backend/lexicons/` にスキーマを置き、PDSへ書き込む前に検証します。
- グローバルの取得と検索には公開インデックスを使います。ローカル検索にはtrigramトークナイザーを使うSQLite FTS5を使用します。
- 外部記事の本文はReadabilityで取得し、ammoniaでサニタイズして、ローカルの文書キャッシュに保存します。
- ローカルデータはTauriのアプリデータディレクトリ（`yomi.db`）にあります。セッションはOSのキーチェーン、キャッシュ画像はアプリのキャッシュディレクトリを使います。

グローバルの取得とプロフィール表示には、次の公開サービスを使います。

- `ufos-api.microcosm.blue`: 最近の `site.standard.document` レコード
- `standard-reader.app`: Standard Readerの検索
- `pub-search.waow.tech`: グローバルのキーワード検索
- `public.api.bsky.app`: Blueskyのアクター検索、プロフィール、投稿
- 著者のPDSエンドポイント: リポジトリとBLOB

## プロジェクト構成

```text
 backend/    Tauri 2 application, Rust commands, AT Protocol client, SQLite storage
  lexicons/          Yomi独自レコードのLexiconスキーマ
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

## 開発

### 必要な環境

- Node.jsとpnpm
- Rustの安定版ツールチェーン
- お使いのOS向けのTauri 2の前提環境（ビルドツール、WindowsではWebView2、LinuxではWebKitGTK）
- macOS、Windows、Linuxのいずれかのデスクトップ環境

### セットアップ

```bash
pnpm install
pnpm tauri:dev
```

`pnpm tauri:dev` はViteの開発サーバーとデスクトップアプリを起動します。フロントエンドだけなら `pnpm dev` で `http://localhost:1420` から開けますが、TauriのコマンドとデスクトップAPIを使うにはデスクトップアプリが必要です。

### チェックとビルド

```bash
pnpm check
pnpm build
pnpm tauri:build
```

バックエンドのテストは次のコマンドで実行します。

```bash
cd backend
cargo test
```

Tauriのバンドル設定はWindows向けにNSISとMSI、Linux向けにDEBとAppImage、macOS向けにDMGを対象にしています。アプリのバージョンとバンドルのメタデータは `backend/tauri.conf.json` にあります。

## 支援

Yomiが役に立った場合は、次の方法で開発を支援できます。

- [GitHub Sponsors](https://github.com/sponsors/rmc8)
- [Buy Me a Coffee](https://buymeacoffee.com/rmc8)
- [OFUSE](https://ofuse.me/rmc8)

## 設定

`.env` はGitの管理対象外です。`.example.env` にはテストアカウント用の任意のプレースホルダー（`YOMI_TEST_HANDLE` と `YOMI_TEST_APP_PASSWORD`）があります。通常のアプリ利用で環境変数は不要で、アカウントはアプリ内のログインダイアログから追加します。
