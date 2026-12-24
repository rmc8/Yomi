export type Locale = "en" | "ja" | "de" | "fr" | "pt" | "es" | "ko";

export interface FeatureCopy {
	title: string;
	description: string;
	items: string[];
}

export interface PreviewArticle {
	title: string;
	meta: string;
}

export interface Dictionary {
	meta: {
		title: string;
		description: string;
	};
	nav: {
		mainLabel: string;
		features: string;
		github: string;
		themeToggle: string;
		languageLabel: string;
	};
	hero: {
		eyebrow: string;
		titleLine1: string;
		titleLine2: string;
		descriptionLead: string;
		description: string;
		viewOnGithub: string;
		exploreFeatures: string;
		stack: { name: string; role: string }[];
	};
	featuresHeading: string;
	featuresDescription: string;
	features: FeatureCopy[];
	openProtocols: {
		heading: string;
		description: string;
		cta: string;
	};
	support: {
		heading: string;
	};
	footer: {
		tagline: string;
		licensePrefix: string;
		licenseSuffix: string;
	};
	preview: {
		label: string;
		home: string;
		synced: string;
		following: string;
		itemCount: string;
		articles: PreviewArticle[];
		body1: string;
		body2: string;
		mirror: string;
	};
}
