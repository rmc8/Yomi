import type { Dictionary } from "../types";

const en: Dictionary = {
	meta: {
		title: "Yomi — A desktop reader and editor for Standard.site",
		description: "Yomi is a desktop reader and editor for Standard.site on the AT Protocol.",
	},
	nav: {
		mainLabel: "Main navigation",
		features: "Features",
		github: "GitHub",
		themeToggle: "Toggle color theme",
		languageLabel: "Change language",
	},
	hero: {
		eyebrow: "A desktop reader and editor for Standard.site",
		titleLine1: "Read the open network",
		titleLine2: "Write to your PDS",
		descriptionLead: "Yomi",
		description:
			" is a desktop reader and editor for Standard.site on the AT Protocol. Follow long-form writing from across the network, draft in a focused editor, and publish straight to your PDS.",
		viewOnGithub: "View on GitHub",
		exploreFeatures: "Explore features",
		stack: [
			{ name: "backend/", role: "Tauri, Rust, SQLite" },
			{ name: "frontend/", role: "SvelteKit UI" },
			{ name: "lexicons/", role: "app.yomi.* schemas" },
		],
	},
	featuresHeading: "What Yomi brings together",
	featuresDescription:
		"Discovery, reading, drafting, and publishing in one native desktop app.",
	features: [
		{
			title: "Reader",
			description:
				"Follow, discover, search, bookmark, and read long-form articles from around the AT Protocol network.",
			items: [
				"Following, Discover, Unread, and Bookmarks feeds",
				"Local full-text search and global index search",
				"Table of contents, cover images, and reading progress",
				"Rich content from Standard.site, Mochott, and more",
			],
		},
		{
			title: "Editor",
			description:
				"Write with a block editor, Markdown editor, or preview mode, then publish to the author's PDS.",
			items: [
				"Slash commands, tables, code blocks, and link cards",
				"Drag-and-drop image uploads as PDS blobs",
				"Local drafts with history and version restore",
				"Delivery to Standard.site publications and Mochott",
			],
		},
		{
			title: "Accounts and sync",
			description:
				"Use multiple accounts with secure sessions, background sync, and native desktop integration.",
			items: [
				"AT Protocol OAuth 2.1 or app password sign-in",
				"Sessions stored in the operating system keychain",
				"Background sync with tray unread counts",
				"Desktop notifications for new articles",
			],
		},
		{
			title: "Portability",
			description:
				"Bring existing writing with you and take your local data out in open formats.",
			items: [
				"Export as Markdown ZIP or JSON",
				"Import Markdown, WordPress WXR, RSS, Atom, and WhiteWind",
				"Light, dark, and system themes",
				"Interface translations in seven languages",
			],
		},
	],
	openProtocols: {
		heading: "Built on open protocols",
		description:
			"Published articles live on the author's PDS. Yomi reads and writes Standard.site and Mochott records through AT Protocol, with local storage in SQLite.",
		cta: "Read the source on GitHub",
	},
	support: {
		heading: "Support Yomi",
	},
	footer: {
		tagline: "Yomi — a desktop reader and editor for Standard.site on the AT Protocol.",
		licensePrefix: "Open source under",
		licenseSuffix: "",
	},
	preview: {
		label: "Yomi reader preview",
		home: "— Following",
		synced: "Synced",
		following: "Following",
		itemCount: "200 items",
		articles: [
			{
				title: "Building a desktop reader for Standard.site",
				meta: "yomi.rmc-8.com · 10 min read",
			},
			{ title: "Publishing to Standard.site from Yomi", meta: "yomi.rmc-8.com · 6 min read" },
			{ title: "Reading long-form posts from your PDS", meta: "yomi.rmc-8.com · 12 min read" },
		],
		body1:
			"Yomi keeps the article list close and gives the text the rest of the window. It reads Standard.site documents from the author's PDS and stores a local copy in SQLite for fast search.",
		body2:
			"Drafts stay local while writing, then publish as site.standard.document records. Mochott profiles and articles are supported too.",
		mirror: "Mochott mirror",
	},
};

export default en;
