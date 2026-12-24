import type { Dictionary } from "../types";

const ja: Dictionary = {
	meta: {
		title: "Yomi — Standard.siteのためのデスクトップリーダー＆エディター",
		description: "YomiはAT Protocol上のStandard.siteを読む・書くためのデスクトップアプリです。",
	},
	nav: {
		mainLabel: "メインナビゲーション",
		features: "機能",
		github: "GitHub",
		themeToggle: "カラーテーマを切り替える",
		languageLabel: "言語を切り替える",
	},
	hero: {
		eyebrow: "Standard.siteを読む・書くためのデスクトップアプリ",
		titleLine1: "開かれたネットワークを読む。",
		titleLine2: "自分のPDSに書く。",
		descriptionLead: "Yomi",
		description:
			"は、AT Protocol上のStandard.siteを読む・書くためのデスクトップアプリです。ネットワーク全体の長文をフォローし、集中できるエディターで下書きを書き、そのままPDSに公開できます。",
		viewOnGithub: "GitHubで見る",
		exploreFeatures: "機能を見る",
		stack: [
			{ name: "backend/", role: "Tauri、Rust、SQLite" },
			{ name: "frontend/", role: "SvelteKitのUI" },
			{ name: "lexicons/", role: "app.yomi.*スキーマ" },
		],
	},
	featuresHeading: "Yomiでできること",
	featuresDescription: "発見、読書、下書き、公開をひとつのネイティブデスクトップアプリにまとめました。",
	features: [
		{
			title: "リーダー",
			description:
				"AT Protocolネットワークの長文記事をフォローし、見つけ、検索し、ブックマークして読めます。",
			items: [
				"フォロー、発見、未読、ブックマークの各フィード",
				"ローカル全文検索とグローバルインデックス検索",
				"目次、カバー画像、読書進捗",
				"Standard.siteなどのリッチコンテンツ表示",
			],
		},
		{
			title: "エディター",
			description:
				"ブロックエディター、Markdownエディター、プレビューで書き、著者のPDSに公開できます。",
			items: [
				"スラッシュコマンド、表、コードブロック、リンクカード",
				"ドラッグ＆ドロップで画像をPDSのBLOBとしてアップロード",
				"履歴とバージョン復元に対応したローカル下書き",
				"Standard.siteのPublicationへの配信",
			],
		},
		{
			title: "アカウントと同期",
			description:
				"複数アカウントを安全なセッションで管理し、バックグラウンド同期とデスクトップ連携を利用できます。",
			items: [
				"AT Protocol OAuth 2.1またはアプリパスワードでログイン",
				"セッションはOSのキーチェーンに保存",
				"トレイの未読数表示とバックグラウンド同期",
				"新着記事のデスクトップ通知",
			],
		},
		{
			title: "データの持ち出し",
			description: "既存の原稿を取り込み、ローカルデータをオープンな形式で持ち出せます。",
			items: [
				"Markdown ZIPまたはJSONでエクスポート",
				"Markdown、WordPress WXR、RSS、Atom、WhiteWindをインポート",
				"ライト、ダーク、システムテーマ",
				"7言語のインターフェース翻訳",
			],
		},
	],
	openProtocols: {
		heading: "オープンなプロトコルの上に",
		description:
			"公開した記事は著者のPDSに残ります。YomiはAT Protocolを通じてStandard.siteのレコードを読み書きし、ローカルではSQLiteに保存します。",
		cta: "GitHubでソースを読む",
	},
	support: {
		heading: "Yomiを支援する",
	},
	footer: {
		tagline: "Yomi — AT Protocol上のStandard.siteを読む・書くためのデスクトップアプリ。",
		licensePrefix: "オープンソース（",
		licenseSuffix: "）",
	},
	preview: {
		label: "Yomiのリーダー画面プレビュー",
		home: "— フォロー",
		synced: "同期済み",
		following: "フォロー",
		itemCount: "200件",
		articles: [
			{
				title: "Standard.siteを読むデスクトップアプリを作る",
				meta: "yomi.rmc-8.com · 読了目安10分",
			},
			{ title: "YomiからStandard.siteに公開する", meta: "yomi.rmc-8.com · 読了目安6分" },
			{ title: "PDSから長文記事を読む", meta: "yomi.rmc-8.com · 読了目安12分" },
		],
		body1:
			"Yomiは記事一覧を近くに置き、本文にウィンドウの残りを広く使います。著者のPDSからStandard.siteのドキュメントを取得し、SQLiteにローカル保存してすばやく検索できます。",
		body2:
			"下書きはローカルに保存し、公開時にsite.standard.documentレコードとして書き込みます。",
	},
};

export default ja;
