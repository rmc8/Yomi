import type { Dictionary } from "../types";

const de: Dictionary = {
	meta: {
		title: "Yomi — Ein Desktop-Reader und -Editor für Standard.site",
		description: "Yomi ist ein Desktop-Reader und -Editor für Standard.site im AT Protocol.",
	},
	nav: {
		mainLabel: "Hauptnavigation",
		features: "Funktionen",
		github: "GitHub",
		themeToggle: "Farbschema wechseln",
		languageLabel: "Sprache wechseln",
	},
	hero: {
		eyebrow: "Ein Desktop-Reader und -Editor für Standard.site",
		titleLine1: "Das offene Netzwerk lesen",
		titleLine2: "In den eigenen PDS schreiben",
		descriptionLead: "Yomi",
		description:
			" ist ein Desktop-Reader und -Editor für Standard.site im AT Protocol. Folgen Sie Longform-Beiträgen aus dem Netzwerk, entwerfen Sie Artikel in einem fokussierten Editor und veröffentlichen Sie direkt in Ihrem PDS.",
		viewOnGithub: "Auf GitHub ansehen",
		exploreFeatures: "Funktionen entdecken",
		stack: [
			{ name: "backend/", role: "Tauri, Rust, SQLite" },
			{ name: "frontend/", role: "SvelteKit-Oberfläche" },
			{ name: "lexicons/", role: "app.yomi.*-Schemas" },
		],
	},
	featuresHeading: "Was Yomi zusammenbringt",
	featuresDescription:
		"Entdecken, Lesen, Entwerfen und Veröffentlichen in einer nativen Desktop-App.",
	features: [
		{
			title: "Reader",
			description:
				"Folgen, entdecken, durchsuchen, bookmarken und Longform-Artikel aus dem AT-Protocol-Netzwerk lesen.",
			items: [
				"Feeds für Folgen, Entdecken, Ungelesen und Lesezeichen",
				"Lokale Volltextsuche und globale Indexsuche",
				"Inhaltsverzeichnis, Titelbilder und Lesefortschritt",
				"Rich Content von Standard.site, Mochott und mehr",
			],
		},
		{
			title: "Editor",
			description:
				"Mit Block-Editor, Markdown-Editor oder Vorschau schreiben und dann im PDS des Autors veröffentlichen.",
			items: [
				"Slash-Befehle, Tabellen, Codeblöcke und Linkkarten",
				"Bilder per Drag & Drop als PDS-Blobs hochladen",
				"Lokale Entwürfe mit Verlauf und Versionswiederherstellung",
				"Zustellung an Standard.site-Publications und Mochott",
			],
		},
		{
			title: "Konten und Synchronisierung",
			description:
				"Mehrere Konten mit sicheren Sitzungen, Hintergrund-Sync und nativer Desktop-Integration nutzen.",
			items: [
				"Anmeldung mit AT Protocol OAuth 2.1 oder App-Passwort",
				"Sitzungen im Schlüsselbund des Betriebssystems",
				"Hintergrund-Sync mit ungelesenen Zählern im Tray",
				"Desktop-Benachrichtigungen für neue Artikel",
			],
		},
		{
			title: "Daten mitnehmen",
			description:
				"Bestehende Texte mitbringen und lokale Daten in offenen Formaten exportieren.",
			items: [
				"Export als Markdown-ZIP oder JSON",
				"Import von Markdown, WordPress WXR, RSS, Atom und WhiteWind",
				"Helle, dunkle und System-Designs",
				"Oberflächenübersetzungen in sieben Sprachen",
			],
		},
	],
	openProtocols: {
		heading: "Auf offenen Protokollen gebaut",
		description:
			"Veröffentlichte Artikel bleiben im PDS des Autors. Yomi liest und schreibt Standard.site- und Mochott-Datensätze über AT Protocol und speichert lokal in SQLite.",
		cta: "Quellcode auf GitHub lesen",
	},
	support: {
		heading: "Yomi unterstützen",
	},
	footer: {
		tagline: "Yomi — ein Desktop-Reader und -Editor für Standard.site im AT Protocol.",
		licensePrefix: "Open Source unter",
		licenseSuffix: "",
	},
	preview: {
		label: "Vorschau des Yomi-Readers",
		home: "— Folgen",
		synced: "Synchronisiert",
		following: "Folgen",
		itemCount: "200 Einträge",
		articles: [
			{
				title: "Einen Desktop-Reader für Standard.site bauen",
				meta: "yomi.rmc-8.com · 10 Min. Lesezeit",
			},
			{
				title: "Aus Yomi auf Standard.site veröffentlichen",
				meta: "yomi.rmc-8.com · 6 Min. Lesezeit",
			},
			{
				title: "Longform-Beiträge aus dem eigenen PDS lesen",
				meta: "yomi.rmc-8.com · 12 Min. Lesezeit",
			},
		],
		body1:
			"Yomi hält die Artikelliste nah und überlässt dem Text den Rest des Fensters. Die App liest Standard.site-Dokumente aus dem PDS des Autors und speichert lokal in SQLite für eine schnelle Suche.",
		body2:
			"Entwürfe bleiben beim Schreiben lokal und werden beim Veröffentlichen als site.standard.document-Datensätze geschrieben. Mochott-Profile und -Artikel werden ebenfalls unterstützt.",
		mirror: "Mochott-Spiegel",
	},
};

export default de;
