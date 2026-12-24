import type { Dictionary } from "../types";

const fr: Dictionary = {
	meta: {
		title: "Yomi — Un lecteur et éditeur de bureau pour Standard.site",
		description: "Yomi est un lecteur et éditeur de bureau pour Standard.site sur AT Protocol.",
	},
	nav: {
		mainLabel: "Navigation principale",
		features: "Fonctionnalités",
		github: "GitHub",
		themeToggle: "Changer le thème",
		languageLabel: "Changer de langue",
	},
	hero: {
		eyebrow: "Un lecteur et éditeur de bureau pour Standard.site",
		titleLine1: "Lire le réseau ouvert",
		titleLine2: "Écrire dans votre PDS",
		descriptionLead: "Yomi",
		description:
			" est un lecteur et éditeur de bureau pour Standard.site sur AT Protocol. Suivez des textes longs publiés sur le réseau, rédigez dans un éditeur épuré et publiez directement dans votre PDS.",
		viewOnGithub: "Voir sur GitHub",
		exploreFeatures: "Découvrir les fonctionnalités",
		stack: [
			{ name: "backend/", role: "Tauri, Rust, SQLite" },
			{ name: "frontend/", role: "Interface SvelteKit" },
			{ name: "lexicons/", role: "Schémas app.yomi.*" },
		],
	},
	featuresHeading: "Ce que réunit Yomi",
	featuresDescription:
		"Découverte, lecture, rédaction et publication dans une seule application de bureau native.",
	features: [
		{
			title: "Lecteur",
			description:
				"Suivez, découvrez, recherchez, enregistrez et lisez des articles longs publiés sur le réseau AT Protocol.",
			items: [
				"Fils Abonnements, Découverte, Non lus et Favoris",
				"Recherche plein texte locale et recherche dans l'index global",
				"Sommaire, images de couverture et progression de lecture",
				"Contenus enrichis de Standard.site, Mochott et plus",
			],
		},
		{
			title: "Éditeur",
			description:
				"Écrivez dans un éditeur par blocs, en Markdown ou en aperçu, puis publiez dans le PDS de l'auteur.",
			items: [
				"Commandes slash, tableaux, blocs de code et cartes de liens",
				"Images envoyées par glisser-déposer sous forme de blobs PDS",
				"Brouillons locaux avec historique et restauration de version",
				"Publication vers les publications Standard.site et Mochott",
			],
		},
		{
			title: "Comptes et synchronisation",
			description:
				"Utilisez plusieurs comptes avec des sessions sécurisées, la synchronisation en arrière-plan et l'intégration native au bureau.",
			items: [
				"Connexion via AT Protocol OAuth 2.1 ou mot de passe d'application",
				"Sessions conservées dans le trousseau du système d'exploitation",
				"Synchronisation en arrière-plan avec compteur de non-lus dans la barre des menus",
				"Notifications de bureau pour les nouveaux articles",
			],
		},
		{
			title: "Portabilité",
			description:
				"Importez vos écrits existants et exportez vos données locales dans des formats ouverts.",
			items: [
				"Export en ZIP Markdown ou JSON",
				"Import Markdown, WordPress WXR, RSS, Atom et WhiteWind",
				"Thèmes clair, sombre et système",
				"Interface traduite en sept langues",
			],
		},
	],
	openProtocols: {
		heading: "Construit sur des protocoles ouverts",
		description:
			"Les articles publiés restent dans le PDS de l'auteur. Yomi lit et écrit les enregistrements Standard.site et Mochott via AT Protocol, avec un stockage local dans SQLite.",
		cta: "Lire le code source sur GitHub",
	},
	support: {
		heading: "Soutenir Yomi",
	},
	footer: {
		tagline: "Yomi — un lecteur et éditeur de bureau pour Standard.site sur AT Protocol.",
		licensePrefix: "Logiciel libre sous",
		licenseSuffix: "",
	},
	preview: {
		label: "Aperçu du lecteur Yomi",
		home: "— Abonnements",
		synced: "Synchronisé",
		following: "Abonnements",
		itemCount: "200 éléments",
		articles: [
			{
				title: "Créer un lecteur de bureau pour Standard.site",
				meta: "yomi.rmc-8.com · 10 min de lecture",
			},
			{
				title: "Publier sur Standard.site depuis Yomi",
				meta: "yomi.rmc-8.com · 6 min de lecture",
			},
			{
				title: "Lire des articles longs depuis son PDS",
				meta: "yomi.rmc-8.com · 12 min de lecture",
			},
		],
		body1:
			"Yomi garde la liste des articles à proximité et laisse le reste de la fenêtre au texte. L'application lit les documents Standard.site depuis le PDS de l'auteur et en conserve une copie locale dans SQLite pour une recherche rapide.",
		body2:
			"Les brouillons restent en local pendant l'écriture, puis sont publiés sous forme d'enregistrements site.standard.document. Les profils et articles Mochott sont également pris en charge.",
		mirror: "Miroir Mochott",
	},
};

export default fr;
