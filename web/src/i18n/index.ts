import type { Dictionary, Locale } from "./types";
import de from "./messages/de";
import en from "./messages/en";
import es from "./messages/es";
import fr from "./messages/fr";
import ja from "./messages/ja";
import ko from "./messages/ko";
import pt from "./messages/pt";

export type { Dictionary, Locale };

export const defaultLocale: Locale = "en";

export const localeConfigs = [
	{ code: "en", htmlLang: "en", label: "English", ogLocale: "en_US", isCjk: false },
	{ code: "ja", htmlLang: "ja", label: "日本語", ogLocale: "ja_JP", isCjk: true },
	{ code: "de", htmlLang: "de", label: "Deutsch", ogLocale: "de_DE", isCjk: false },
	{ code: "fr", htmlLang: "fr", label: "Français", ogLocale: "fr_FR", isCjk: false },
	{ code: "pt", htmlLang: "pt", label: "Português", ogLocale: "pt_BR", isCjk: false },
	{ code: "es", htmlLang: "es", label: "Español", ogLocale: "es_ES", isCjk: false },
	{ code: "ko", htmlLang: "ko", label: "한국어", ogLocale: "ko_KR", isCjk: true },
] as const satisfies readonly {
	code: Locale;
	htmlLang: string;
	label: string;
	ogLocale: string;
	isCjk: boolean;
}[];

const dictionaries: Record<Locale, Dictionary> = {
	en,
	ja,
	de,
	fr,
	pt,
	es,
	ko,
};

export function getDictionary(locale: Locale): Dictionary {
	return dictionaries[locale];
}

export function getLocaleConfig(locale: Locale) {
	return localeConfigs.find((config) => config.code === locale) ?? localeConfigs[0];
}

export function getLocalePath(locale: Locale): string {
	return locale === defaultLocale ? "/" : `/${locale}/`;
}
