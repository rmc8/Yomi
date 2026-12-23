import { browser } from "$app/environment";

export type Locale = "ja" | "en" | "ko" | "es" | "pt" | "fr" | "de";

export const LOCALE_OPTIONS: { value: Locale; label: string }[] = [
  { value: "ja", label: "日本語" },
  { value: "en", label: "English" },
  { value: "ko", label: "한국어" },
  { value: "es", label: "Español" },
  { value: "pt", label: "Português" },
  { value: "fr", label: "Français" },
  { value: "de", label: "Deutsch" }
];

const MESSAGES: Record<Locale, Record<string, string>> = {
  ja: {
    "tab.following": "フォロー",
    "tab.discover": "グローバル",
    "tab.unread": "未読",
    "tab.bookmarked": "ブックマーク",
    "action.write": "書く",
    "action.login": "ログイン",
    "action.discover": "新着",
    "action.addAuthor": "著者追加",
    "action.random": "ランダム",
    "action.search": "検索",
    "action.list": "一覧",
    "action.save": "保存",
    "action.delete": "削除",
    "action.publish": "公開",
    "action.update": "更新",
    "theme.system": "テーマ: システム",
    "theme.light": "テーマ: ライト",
    "theme.dark": "テーマ: ダーク"
  },
  en: {
    "tab.following": "Following",
    "tab.discover": "Discover",
    "tab.unread": "Unread",
    "tab.bookmarked": "Bookmarks",
    "action.write": "Write",
    "action.login": "Sign in",
    "action.discover": "Fetch",
    "action.addAuthor": "Add author",
    "action.random": "Random",
    "action.search": "Search",
    "action.list": "List",
    "action.save": "Save",
    "action.delete": "Delete",
    "action.publish": "Publish",
    "action.update": "Update",
    "theme.system": "Theme: System",
    "theme.light": "Theme: Light",
    "theme.dark": "Theme: Dark"
  },
  ko: {
    "tab.following": "팔로잉",
    "tab.discover": "글로벌",
    "tab.unread": "안 읽음",
    "tab.bookmarked": "북마크",
    "action.write": "글쓰기",
    "action.login": "로그인",
    "action.discover": "새 글",
    "action.addAuthor": "저자 추가",
    "action.random": "랜덤",
    "action.search": "검색",
    "action.list": "목록",
    "action.save": "저장",
    "action.delete": "삭제",
    "action.publish": "게시",
    "action.update": "수정",
    "theme.system": "테마: 시스템",
    "theme.light": "테마: 라이트",
    "theme.dark": "테마: 다크"
  },
  es: {
    "tab.following": "Siguiendo",
    "tab.discover": "Descubrir",
    "tab.unread": "No leídos",
    "tab.bookmarked": "Guardados",
    "action.write": "Escribir",
    "action.login": "Entrar",
    "action.discover": "Actualizar",
    "action.addAuthor": "Añadir autor",
    "action.random": "Aleatorio",
    "action.search": "Buscar",
    "action.list": "Lista",
    "action.save": "Guardar",
    "action.delete": "Eliminar",
    "action.publish": "Publicar",
    "action.update": "Actualizar",
    "theme.system": "Tema: Sistema",
    "theme.light": "Tema: Claro",
    "theme.dark": "Tema: Oscuro"
  },
  pt: {
    "tab.following": "Seguindo",
    "tab.discover": "Descobrir",
    "tab.unread": "Não lidos",
    "tab.bookmarked": "Salvos",
    "action.write": "Escrever",
    "action.login": "Entrar",
    "action.discover": "Buscar novos",
    "action.addAuthor": "Adicionar autor",
    "action.random": "Aleatório",
    "action.search": "Buscar",
    "action.list": "Lista",
    "action.save": "Salvar",
    "action.delete": "Excluir",
    "action.publish": "Publicar",
    "action.update": "Atualizar",
    "theme.system": "Tema: Sistema",
    "theme.light": "Tema: Claro",
    "theme.dark": "Tema: Escuro"
  },
  fr: {
    "tab.following": "Abonnements",
    "tab.discover": "Découvrir",
    "tab.unread": "Non lus",
    "tab.bookmarked": "Favoris",
    "action.write": "Écrire",
    "action.login": "Connexion",
    "action.discover": "Actualiser",
    "action.addAuthor": "Ajouter auteur",
    "action.random": "Aléatoire",
    "action.search": "Rechercher",
    "action.list": "Liste",
    "action.save": "Enregistrer",
    "action.delete": "Supprimer",
    "action.publish": "Publier",
    "action.update": "Mettre à jour",
    "theme.system": "Thème : Système",
    "theme.light": "Thème : Clair",
    "theme.dark": "Thème : Sombre"
  },
  de: {
    "tab.following": "Folge ich",
    "tab.discover": "Entdecken",
    "tab.unread": "Ungelesen",
    "tab.bookmarked": "Lesezeichen",
    "action.write": "Schreiben",
    "action.login": "Anmelden",
    "action.discover": "Laden",
    "action.addAuthor": "Autor hinzufügen",
    "action.random": "Zufällig",
    "action.search": "Suchen",
    "action.list": "Liste",
    "action.save": "Speichern",
    "action.delete": "Löschen",
    "action.publish": "Veröffentlichen",
    "action.update": "Aktualisieren",
    "theme.system": "Design: System",
    "theme.light": "Design: Hell",
    "theme.dark": "Design: Dunkel"
  }
};

const STORAGE_KEY = "yomi-locale";
const SUPPORTED: Locale[] = ["ja", "en", "ko", "es", "pt", "fr", "de"];

function detectInitialLocale(): Locale {
  if (!browser) return "ja";
  const saved = localStorage.getItem(STORAGE_KEY) as Locale | null;
  if (saved && SUPPORTED.includes(saved)) return saved;
  const nav = (navigator.language || "ja").slice(0, 2).toLowerCase() as Locale;
  return SUPPORTED.includes(nav) ? nav : "en";
}

class I18nStore {
  locale = $state<Locale>(detectInitialLocale());

  set(next: Locale) {
    this.locale = next;
    if (browser) {
      localStorage.setItem(STORAGE_KEY, next);
      document.documentElement.lang = next;
    }
  }

  t(key: string): string {
    return MESSAGES[this.locale]?.[key] ?? MESSAGES.en[key] ?? key;
  }
}

export const i18n = new I18nStore();
