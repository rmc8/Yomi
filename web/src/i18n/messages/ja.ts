import type { Dictionary } from "../types";

const ja: Dictionary = {
	meta: {
		title: "Yomi — Standard.site のためのデスクトップリーダー＆エディター",
		description: "Yomi は AT Protocol 上の Standard.site を読む・書くためのデスクトップアプリです。",
	},
	nav: {
		mainLabel: "メインナビゲーション",
		features: "機能",
		github: "GitHub",
		themeToggle: "カラーテーマを切り替える",
		languageLabel: "言語を切り替える",
	},
	hero: {
		eyebrow: "Standard.site を読む・書くためのデスクトップアプリ",
		titleLine1: "開かれたネットワークを読む。",
		titleLine2: "自分の PDS に書く。",
		descriptionLead: "Yomi",
		description:
			" は、AT Protocol 上の Standard.site を読む・書くためのデスクトップアプリです。ネットワーク全体の長文をフォローし、集中できるエディターで下書きを書き、そのまま PDS に公開できます。",
		viewOnGithub: "GitHub で見る",
		exploreFeatures: "機能を見る",
		stack: [
			{ name: "backend/", role: "Tauri、Rust、SQLite" },
			{ name: "frontend/", role: "SvelteKit の UI" },
			{ name: "lexicons/", role: "app.yomi.* スキーマ" },
		],
	},
	featuresHeading: "Yomi でできること",
	featuresDescription: "発見、読書、下書き、公開をひとつのネイティブデスクトップアプリにまとめました。",
	features: [
		{
			title: "リーダー",
			description:
				"AT Protocol ネットワークの長文記事をフォローし、見つけ、検索し、ブックマークして読めます。",
			items: [
				"フォロー、発見、未読、ブックマークの各フィード",
				"ローカル全文検索とグローバルインデックス検索",
				"目次、カバー画像、読書進捗",
				"Standard.site、Mochott などのリッチコンテンツ表示",
			],
		},
		{
			title: "エディター",
			description:
				"ブロックエディター、Markdown エディター、プレビューで書き、著者の PDS に公開できます。",
			items: [
				"スラッシュコマンド、表、コードブロック、リンクカード",
				"ドラッグ＆ドロップで画像を PDS の BLOB としてアップロード",
				"履歴とバージョン復元に対応したローカル下書き",
				"Standard.site の Publication と Mochott への配信",
			],
		},
		{
			title: "アカウントと同期",
			description:
				"複数アカウントを安全なセッションで管理し、バックグラウンド同期とデスクトップ連携を利用できます。",
			items: [
				"AT Protocol OAuth 2.1 またはアプリパスワードでログイン",
				"セッションは OS のキーチェーンに保存",
				"トレイの未読数表示とバックグラウンド同期",
				"新着記事のデスクトップ通知",
			],
		},
		{
			title: "データの持ち出し",
			description: "既存の原稿を取り込み、ローカルデータをオープンな形式で持ち出せます。",
			items: [
				"Markdown ZIP または JSON でエクスポート",
				"Markdown、WordPress WXR、RSS、Atom、WhiteWind をインポート",
				"ライト、ダーク、システムテーマ",
				"7言語のインターフェース翻訳",
			],
		},
	],
	openProtocols: {
		heading: "オープンなプロトコルの上に",
		description:
			"公開した記事は著者の PDS に残ります。Yomi は AT Protocol を通じて Standard.site と Mochott のレコードを読み書きし、ローカルでは SQLite に保存します。",
		cta: "GitHub でソースを読む",
	},
	support: {
		heading: "Yomi を支援する",
	},
	footer: {
		tagline: "Yomi — AT Protocol 上の Standard.site を読む・書くためのデスクトップアプリ。",
		licensePrefix: "オープンソース（",
		licenseSuffix: "）",
	},
	preview: {
		label: "Yomi のリーダー画面プレビュー",
		home: "— フォロー",
		synced: "同期済み",
		following: "フォロー",
		itemCount: "200件",
		articles: [
			{
				title: "Standard.site を読むデスクトップアプリを作る",
				meta: "yomi.rmc-8.com · 読了目安 10分",
			},
			{ title: "Yomi から Standard.site に公開する", meta: "yomi.rmc-8.com · 読了目安 6分" },
			{ title: "PDS から長文記事を読む", meta: "yomi.rmc-8.com · 読了目安 12分" },
		],
		body1:
			"Yomi は記事一覧を近くに置き、本文にウィンドウの残りを広く使います。著者の PDS から Standard.site のドキュメントを取得し、SQLite にローカル保存してすばやく検索できます。",
		body2:
			"下書きはローカルに保存し、公開時に site.standard.document レコードとして書き込みます。Mochott のプロフィールや記事にも対応しています。",
		mirror: "Mochott にミラー",
	},
};

export default ja;
