<script lang="ts">
  import { onDestroy, onMount, tick } from "svelte";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { listen as listenEvent } from "@tauri-apps/api/event";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import DOMPurify from "dompurify";
  import { cn } from "#lib/utils";
  import { Button } from "#lib/components/ui/button";
  import { Input } from "#lib/components/ui/input";
  import { Badge } from "#lib/components/ui/badge";
  import { Separator } from "#lib/components/ui/separator";
  import { Skeleton } from "#lib/components/ui/skeleton";
  import { Slider } from "#lib/components/ui/slider";
  import { Spinner } from "#lib/components/ui/spinner";
  import { Switch } from "#lib/components/ui/switch";
  import * as Alert from "#lib/components/ui/alert";
  import * as AlertDialog from "#lib/components/ui/alert-dialog";
  import * as Dialog from "#lib/components/ui/dialog";
  import * as Empty from "#lib/components/ui/empty";
  import * as Field from "#lib/components/ui/field";
  import * as Select from "#lib/components/ui/select";
  import * as Tabs from "#lib/components/ui/tabs";
  import * as ToggleGroup from "#lib/components/ui/toggle-group";
  import SearchIcon from "@lucide/svelte/icons/search";
  import BookmarkIcon from "@lucide/svelte/icons/bookmark";
  import CheckIcon from "@lucide/svelte/icons/check";
  import ShuffleIcon from "@lucide/svelte/icons/shuffle";
  import ExternalLinkIcon from "@lucide/svelte/icons/external-link";
  import BookOpenIcon from "@lucide/svelte/icons/book-open";
  import CircleAlertIcon from "@lucide/svelte/icons/circle-alert";
  import ArrowLeftIcon from "@lucide/svelte/icons/arrow-left";
  import RefreshCwIcon from "@lucide/svelte/icons/refresh-cw";
  import CompassIcon from "@lucide/svelte/icons/compass";
  import PenLineIcon from "@lucide/svelte/icons/pen-line";
  import PrinterIcon from "@lucide/svelte/icons/printer";
  import SettingsIcon from "@lucide/svelte/icons/settings";
  import { i18n, LOCALE_OPTIONS, type Locale } from "#lib/i18n.svelte";
  import { hasSensitiveLabel, parseLabels } from "#lib/labels";
  import { highlightPlain, renderMarkdown, withHeadingIds, type TocEntry } from "#lib/markdown";
  import { backgroundStore } from "#lib/background.svelte";
  import {
    ACCENT_OPTIONS,
    FONT_OPTIONS,
    LABEL_MODE_OPTIONS,
    themeStore,
    type AccentColor,
    type LabelMode,
    type ReadingFont,
    type ThemeMode
  } from "#lib/theme.svelte";
  import {
    cacheImage,
    cleanupRemoteImages,
    discoverSearch,
    exportData,
    fetchDiscover,
    fetchReader,
    formatError,
    getDocument,
    getLabelRules,
    importData,
    listAccounts,
    listDocuments,
    listMutedActors,
    linkPreview,
    removeMutedActor,
    loginAppPassword,
    loginOAuth,
    logoutAccount,
    randomDocument,
    searchActors,
    searchDocuments,
    setBookmark,
    setLabelRules,
    setRead,
    setScrollPosition,
    switchAccount,
    syncReadingState,
    syncActor,
    syncSubscriptions
  } from "#lib/api";
  import type {
    AccountSummary,
    ActorSearchResult,
    DocumentFilter,
    DocumentRecord,
    MutedActor
  } from "#lib/types";

  const SUPPORTED_LANGS = new Set(["ja", "en", "ko", "es", "pt", "fr", "de"]);
  const DISCOVER_CATEGORIES = [
    { key: "diary", query: "日記" },
    { key: "tech", query: "テクノロジー" },
    { key: "games", query: "ゲーム" },
    { key: "travel", query: "旅行" },
    { key: "entertainment", query: "エンタメ" },
    { key: "art", query: "アート" },
    { key: "photo", query: "写真" },
    { key: "lifestyle", query: "ライフスタイル" },
    { key: "reading", query: "読書" },
    { key: "gourmet", query: "グルメ" },
    { key: "music", query: "音楽" },
    { key: "anime", query: "アニメ" },
    { key: "manga", query: "漫画" },
    { key: "sports", query: "スポーツ" },
    { key: "health", query: "健康" },
    { key: "business", query: "ビジネス" },
    { key: "science", query: "サイエンス" },
    { key: "education", query: "教育" },
    { key: "politics", query: "政治" }
  ];

  const SHORTCUTS = [
    { keys: "/", label: "shortcuts.search" },
    { keys: "r", label: "shortcuts.random" },
    { keys: "g", label: "shortcuts.discover" },
    { keys: "f", label: "shortcuts.following" },
    { keys: "u", label: "shortcuts.unread" },
    { keys: "b", label: "shortcuts.bookmarked" },
    { keys: "Esc", label: "shortcuts.back" },
    { keys: "?", label: "shortcuts.help" }
  ];

  const SENSITIVE_LABEL_OPTIONS = [
    "nsfw",
    "porn",
    "adult",
    "sensitive",
    "spoiler",
    "graphic-media",
    "gore",
    "violence"
  ];

  function detectDefaultLang(): string {
    if (typeof navigator === "undefined") return "all";
    const code = navigator.language?.slice(0, 2).toLowerCase();
    return code && SUPPORTED_LANGS.has(code) ? code : "all";
  }

  let documents = $state<DocumentRecord[]>([]);
  let selectedUri = $state<string | null>(null);
  let activeTab = $state<"following" | "discover" | "unread" | "bookmarked">("following");
  let langFilter = $state<string>(detectDefaultLang());
  let searchQuery = $state("");
  let loading = $state(false);
  let errorMessage = $state<string | null>(null);
  const LIST_PAGE_SIZE = 200;
  let hasMore = $state(false);
  let loadingMore = $state(false);
  let confirmRemoveBookmarkOpen = $state(false);
  let syncDialogOpen = $state(false);
  let syncHandle = $state("");
  let syncing = $state(false);
  let syncStatus = $state<string | null>(null);
  let actorResults = $state<ActorSearchResult[]>([]);
  let searchingActors = $state(false);
  let fetchingDiscover = $state(false);
  let discoverNotice = $state<string | null>(null);
  let extractingReader = $state(false);
  let extractError = $state<string | null>(null);
  const autoExtractAttempted = new Set<string>();
  let accountDialogOpen = $state(false);
  let settingsDialogOpen = $state(false);
  let mutedActors = $state<MutedActor[]>([]);
  let accounts = $state<AccountSummary[]>([]);
  let loginHandle = $state("");
  let loginPassword = $state("");
  let loggingIn = $state(false);
  let showAppPassword = $state(false);
  let authStatus = $state<string | null>(null);
  let readerPane: HTMLElement | undefined = $state();
  let scrollProgress = $state(0);
  let scrollTimer: ReturnType<typeof setTimeout> | null = null;
  let readerRevealed = $state(false);
  let coverSrc = $state<string | null>(null);
  let transferSource = $state("markdown");
  let transferPath = $state("");
  let transferStatus = $state<string | null>(null);
  let transferring = $state(false);
  let shortcutsOpen = $state(false);
  let readerFindQuery = $state("");
  let readerFindCount = $state(0);
  let readerFindIndex = $state(0);
  let hiddenLabels = $state<string[]>([]);
  let labelRulesStatus = $state<string | null>(null);
  let imageCleanupBusy = $state(false);
  let imageCleanupStatus = $state<string | null>(null);
  let searchNotice = $state<string | null>(null);
  let menuUnlisteners: UnlistenFn[] = [];
  const imageSrcCache = new Map<string, Promise<string>>();

  type UnlistenFn = () => void;

  function isHiddenByLabels(doc: DocumentRecord): boolean {
    if (hiddenLabels.length === 0) return false;
    return parseLabels(doc.labels_json).some((label) =>
      hiddenLabels.includes(label.toLowerCase())
    );
  }

  const visibleDocuments = $derived(
    hiddenLabels.length === 0 ? documents : documents.filter((d) => !isHiddenByLabels(d))
  );

  const LANG_OPTIONS = [
    { value: "all", label: "" },
    { value: "ja", label: "日本語 (JA)" },
    { value: "en", label: "English (EN)" },
    { value: "ko", label: "한국어 (KO)" },
    { value: "es", label: "Español (ES)" },
    { value: "pt", label: "Português (PT)" },
    { value: "fr", label: "Français (FR)" },
    { value: "de", label: "Deutsch (DE)" }
  ];

  const langLabel = $derived(
    LANG_OPTIONS.find((opt) => opt.value === langFilter)?.label || i18n.t("lang.all")
  );

  const activeAccount = $derived(
    accounts.find((a) => a.is_active) ?? accounts[0] ?? null
  );

  const selectedDoc = $derived(
    documents.find((d) => d.uri === selectedUri) ?? null
  );
  const selectedLabels = $derived(parseLabels(selectedDoc?.labels_json));
  const selectedSensitive = $derived(hasSensitiveLabel(selectedDoc));
  const selectedHiddenByLabel = $derived(
    selectedSensitive && !readerRevealed && themeStore.labelMode !== "show"
  );

  function cachedImageUrl(url: string): Promise<string> {
    let pending = imageSrcCache.get(url);
    if (!pending) {
      pending = cacheImage(url)
        .then((path) => convertFileSrc(path))
        .catch(() => url);
      imageSrcCache.set(url, pending);
    }
    return pending;
  }

  function clearReaderFind() {
    if (!readerPane) return;
    const marks = readerPane.querySelectorAll("mark.yomi-find");
    for (const mark of marks) {
      const parent = mark.parentNode;
      if (!parent) continue;
      parent.replaceChild(document.createTextNode(mark.textContent ?? ""), mark);
      parent.normalize();
    }
  }

  function applyReaderFind() {
    if (!readerPane) return;
    clearReaderFind();
    const query = readerFindQuery.trim();
    if (!query) {
      readerFindCount = 0;
      readerFindIndex = 0;
      return;
    }
    const root = readerPane.querySelector(".prose-yomi");
    if (!root) return;
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    const nodes: Text[] = [];
    while (walker.nextNode()) nodes.push(walker.currentNode as Text);
    const lower = query.toLowerCase();
    let total = 0;
    for (const node of nodes) {
      if (!node.nodeValue) continue;
      const text = node.nodeValue;
      const lowered = text.toLowerCase();
      if (!lowered.includes(lower)) continue;
      const frag = document.createDocumentFragment();
      let cursor = 0;
      let found = lowered.indexOf(lower, cursor);
      while (found !== -1) {
        if (found > cursor) frag.appendChild(document.createTextNode(text.slice(cursor, found)));
        const mark = document.createElement("mark");
        mark.className = "yomi-find";
        mark.textContent = text.slice(found, found + query.length);
        frag.appendChild(mark);
        total++;
        cursor = found + query.length;
        found = lowered.indexOf(lower, cursor);
      }
      if (cursor < text.length) frag.appendChild(document.createTextNode(text.slice(cursor)));
      node.parentNode?.replaceChild(frag, node);
    }
    readerFindCount = total;
    if (total > 0) {
      readerFindIndex = 0;
      focusFindMark(0);
    } else {
      readerFindIndex = 0;
    }
  }

  function focusFindMark(index: number) {
    if (!readerPane) return;
    const marks = readerPane.querySelectorAll<HTMLElement>("mark.yomi-find");
    marks.forEach((m) => m.classList.remove("yomi-find-active"));
    const target = marks[index];
    if (!target) return;
    target.classList.add("yomi-find-active");
    target.scrollIntoView({ block: "center", behavior: "smooth" });
  }

  function stepReaderFind(delta: number) {
    if (readerFindCount === 0) return;
    readerFindIndex = (readerFindIndex + delta + readerFindCount) % readerFindCount;
    focusFindMark(readerFindIndex);
  }

  async function hydrateReaderImages() {
    await tick();
    if (!readerPane) return;
    const imgs = readerPane.querySelectorAll<HTMLImageElement>(".prose-yomi img");
    for (const img of imgs) {
      const remote = img.dataset.remoteSrc ?? img.getAttribute("src");
      if (!remote || !/^https?:/i.test(remote)) continue;
      img.dataset.remoteSrc = remote;
      void cachedImageUrl(remote).then((src) => {
        if (img.dataset.remoteSrc === remote) img.src = src;
      });
    }
    const cards = readerPane.querySelectorAll<HTMLElement>(".yomi-og-card[data-url]");
    for (const card of cards) {
      if (card.dataset.ogLoaded === "1") continue;
      const url = card.dataset.url;
      if (!url) continue;
      card.dataset.ogLoaded = "1";
      void linkPreview(url)
        .then((preview) => {
          const title = preview.title?.trim();
          if (!title) return;
          const a = card.querySelector("a");
          if (!a) return;
          const titleEl = card.querySelector<HTMLElement>(".yomi-og-title");
          if (titleEl) titleEl.textContent = title;
          const urlEl = card.querySelector<HTMLElement>(".yomi-og-url");
          if (urlEl) urlEl.textContent = preview.site_name ?? new URL(url).hostname;
          if (preview.description) {
            const desc = document.createElement("span");
            desc.className = "yomi-og-desc";
            desc.textContent = preview.description;
            a.append(desc);
          }
          if (preview.image) {
            const img = document.createElement("img");
            img.className = "yomi-og-image";
            img.setAttribute("loading", "lazy");
            img.src = preview.image;
            a.prepend(img);
          }
          card.classList.add("yomi-og-loaded");
        })
        .catch(() => {});
    }
  }

  $effect(() => {
    const url = selectedDoc?.cover_image_url;
    if (!url) {
      coverSrc = null;
      return;
    }
    let cancelled = false;
    coverSrc = url;
    void cachedImageUrl(url).then((src) => {
      if (!cancelled) coverSrc = src;
    });
    return () => {
      cancelled = true;
    };
  });

  $effect(() => {
    const key = selectedDoc?.uri;
    const syncedAt = selectedDoc?.synced_at;
    const hasBody = Boolean(selectedDoc?.extracted_html || selectedDoc?.text_content);
    if (!key || !hasBody) return;
    void syncedAt;
    void hydrateReaderImages().then(() => applyReaderFind());
  });

  $effect(() => {
    const docKey = selectedDoc?.uri;
    readerFindQuery;
    if (!docKey) return;
    void tick().then(() => applyReaderFind());
  });

  // Automatically extract external article bodies once per document when the record has no body.
  $effect(() => {
    const doc = selectedDoc;
    if (!doc || extractingReader) return;
    if (doc.extracted_html || doc.text_content) return;
    if (!doc.canonical_url) return;
    if (autoExtractAttempted.has(doc.uri)) return;
    autoExtractAttempted.add(doc.uri);
    void handleFetchReader(true);
  });

  function handleKeydown(event: KeyboardEvent) {
    const target = event.target as HTMLElement | null;
    const editable = Boolean(
      target &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.isContentEditable)
    );
    if (event.key === "Escape" && selectedUri) {
      event.preventDefault();
      backToList();
      return;
    }
    if (editable || event.metaKey || event.ctrlKey || event.altKey) return;
    switch (event.key) {
      case "/":
        event.preventDefault();
        document.querySelector<HTMLInputElement>('input[type="search"]')?.focus();
        break;
      case "r":
        void handleRandom();
        break;
      case "g":
        activeTab = "discover";
        void refreshList();
        break;
      case "f":
        activeTab = "following";
        void refreshList();
        break;
      case "u":
        activeTab = "unread";
        void refreshList();
        break;
      case "b":
        activeTab = "bookmarked";
        void refreshList();
        break;
      case "?":
        event.preventDefault();
        shortcutsOpen = true;
        break;
    }
  }

  async function handleExport(format: "zip" | "json") {
    transferring = true;
    transferStatus = null;
    try {
      const path = await exportData(format);
      transferStatus = i18n.t("status.exported", { path });
    } catch (err) {
      transferStatus = i18n.t("status.exportFailed", { error: formatError(err) });
    } finally {
      transferring = false;
    }
  }

  async function handlePickImportFile() {
    try {
      if (transferSource === "whitewind") return;
      const selected = await openDialog({
        multiple: false,
        directory: transferSource === "markdown",
        filters:
          transferSource === "markdown"
            ? undefined
            : [{ name: "Feed XML", extensions: ["xml", "rss", "atom"] }]
      });
      if (typeof selected === "string") {
        transferPath = selected;
      }
    } catch (err) {
      transferStatus = i18n.t("status.importFailed", { error: formatError(err) });
    }
  }

  async function handleImport() {
    const path = transferPath.trim();
    if (!path) return;
    transferring = true;
    transferStatus = null;
    try {
      const count = await importData(transferSource, path);
      transferStatus = i18n.t("status.imported", { count });
      transferPath = "";
      await refreshList();
    } catch (err) {
      transferStatus = i18n.t("status.importFailed", { error: formatError(err) });
    } finally {
      transferring = false;
    }
  }

  function buildFilter(): DocumentFilter {
    const filter: DocumentFilter = {};
    if (activeTab === "following") filter.scope = "following";
    if (activeTab === "discover") filter.scope = "discover";
    if (activeTab === "unread") filter.only_unread = true;
    if (activeTab === "bookmarked") filter.only_bookmarked = true;
    if (langFilter !== "all") filter.lang = langFilter;
    return filter;
  }

  async function refreshList() {
    loading = true;
    errorMessage = null;
    searchNotice = null;
    try {
      const filter = buildFilter();
      const q = searchQuery.trim();
      hasMore = false;
      if (q && activeTab === "discover") {
        try {
          documents = await discoverSearch(q, filter, 50);
        } catch (err) {
          // Remote search unavailable (offline / AppView outage): fall back to local cache.
          documents = await searchDocuments(q, filter);
          searchNotice = i18n.t("list.localFallback");
        }
      } else if (q) {
        documents = await searchDocuments(q, filter);
      } else {
        const page = await listDocuments({ ...filter, limit: LIST_PAGE_SIZE, offset: 0 });
        documents = page;
        hasMore = page.length === LIST_PAGE_SIZE;
      }
    } catch (err) {
      errorMessage = String(err);
    } finally {
      loading = false;
    }
  }

  async function loadMore() {
    if (loadingMore || !hasMore) return;
    loadingMore = true;
    try {
      const filter = buildFilter();
      const page = await listDocuments({
        ...filter,
        limit: LIST_PAGE_SIZE,
        offset: documents.length
      });
      if (page.length > 0) {
        const seen = new Set(documents.map((d) => d.uri));
        documents = [...documents, ...page.filter((d) => !seen.has(d.uri))];
      }
      hasMore = page.length === LIST_PAGE_SIZE;
    } catch (err) {
      errorMessage = String(err);
    } finally {
      loadingMore = false;
    }
  }

  async function openDoc(doc: DocumentRecord) {
    selectedUri = doc.uri;
    readerRevealed = false;
    scrollProgress = doc.scroll_position;
    try {
      const full = await getDocument(doc.uri);
      const idx = documents.findIndex((d) => d.uri === full.uri);
      if (idx >= 0) {
        documents[idx] = full;
      }
      scrollProgress = full.scroll_position;
    } catch (err) {
      errorMessage = String(err);
    }
    await tick();
    if (readerPane) {
      const maxScroll = readerPane.scrollHeight - readerPane.clientHeight;
      readerPane.scrollTop = maxScroll > 0 ? scrollProgress * maxScroll : 0;
    }
  }

  function backToList() {
    clearReaderFind();
    readerFindQuery = "";
    readerFindCount = 0;
    selectedUri = null;
    scrollProgress = 0;
  }

  async function handleRandom() {
    try {
      const doc = await randomDocument();
      if (!documents.some((d) => d.uri === doc.uri)) {
        activeTab = "discover";
        searchQuery = "";
        await refreshList();
      }
      await openDoc(doc);
    } catch (err) {
      errorMessage = String(err);
    }
  }

  async function toggleRead() {
    if (!selectedDoc) return;
    const next = !selectedDoc.is_read;
    try {
      await setRead(selectedDoc.uri, next);
      selectedDoc.is_read = next;
    } catch (err) {
      errorMessage = String(err);
    }
  }

  async function handleBookmarkClick() {
    if (!selectedDoc) return;
    if (selectedDoc.is_bookmarked) {
      confirmRemoveBookmarkOpen = true;
      return;
    }
    try {
      const ts = await setBookmark(selectedDoc.uri, true);
      selectedDoc.is_bookmarked = true;
      selectedDoc.bookmarked_at = ts;
    } catch (err) {
      errorMessage = String(err);
    }
  }

  async function confirmRemoveBookmark() {
    if (!selectedDoc) return;
    try {
      await setBookmark(selectedDoc.uri, false);
      selectedDoc.is_bookmarked = false;
      selectedDoc.bookmarked_at = null;
      confirmRemoveBookmarkOpen = false;
      if (activeTab === "bookmarked") {
        await refreshList();
        if (!documents.some((d) => d.uri === selectedUri)) {
          backToList();
        }
      }
    } catch (err) {
      errorMessage = String(err);
    }
  }

  async function handleSync(targetOverride?: string) {
    const target = (targetOverride ?? syncHandle).trim();
    if (!target) return;
    syncing = true;
    syncStatus = null;
    try {
      const count = await syncActor(target);
      syncStatus = i18n.t("status.synced", { target, count });
      await refreshList();
    } catch (err) {
      syncStatus = i18n.t("status.syncFailed", { error: formatError(err) });
    } finally {
      syncing = false;
    }
  }

  async function handleSearchActors() {
    const q = syncHandle.trim();
    if (!q) return;
    searchingActors = true;
    syncStatus = null;
    try {
      actorResults = await searchActors(q);
      if (actorResults.length === 0) {
        syncStatus = i18n.t("status.accountNotFound");
      }
    } catch (err) {
      syncStatus = i18n.t("status.searchFailed", { error: formatError(err) });
    } finally {
      searchingActors = false;
    }
  }

  async function handleFetchDiscover() {
    fetchingDiscover = true;
    errorMessage = null;
    discoverNotice = null;
    try {
      const count = await fetchDiscover(200);
      await refreshList();
      discoverNotice = i18n.t("status.discoverFetched", { count });
    } catch (err) {
      errorMessage = String(err);
    } finally {
      fetchingDiscover = false;
    }
  }

  async function handleFetchReader(automatic = false) {
    if (!selectedDoc) return;
    extractingReader = true;
    errorMessage = null;
    extractError = null;
    try {
      const updated = await fetchReader(selectedDoc.uri);
      const idx = documents.findIndex((d) => d.uri === updated.uri);
      if (idx >= 0) {
        documents[idx] = updated;
      }
      if (!updated.extracted_html && !updated.text_content) {
        extractError = i18n.t("reader.autoExtractEmpty");
      }
    } catch (err) {
      const message = formatError(err);
      if (automatic) {
        extractError = i18n.t("reader.autoExtractFailed", { error: message });
      } else {
        errorMessage = message;
      }
    } finally {
      extractingReader = false;
    }
  }

  function handleScroll() {
    if (!selectedDoc || !readerPane) return;
    const uri = selectedDoc.uri;
    const maxScroll = readerPane.scrollHeight - readerPane.clientHeight;
    const ratio = maxScroll > 0 ? readerPane.scrollTop / maxScroll : 0;
    scrollProgress = Math.max(0, Math.min(1, ratio));
    if (scrollTimer) clearTimeout(scrollTimer);
    scrollTimer = setTimeout(() => {
      selectedDoc.scroll_position = scrollProgress;
      void setScrollPosition(uri, scrollProgress);
    }, 200);
  }

  function formatDate(iso: string): string {
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return iso;
    return d.toLocaleDateString(i18n.locale, {
      year: "numeric",
      month: "2-digit",
      day: "2-digit"
    });
  }

  function parseTags(json: string | null): string[] {
    if (!json) return [];
    try {
      const parsed = JSON.parse(json);
      return Array.isArray(parsed) ? parsed.filter((x) => typeof x === "string") : [];
    } catch {
      return [];
    }
  }

  function estimateMinutes(contentLength: number): number {
    if (!contentLength) return 1;
    return Math.max(1, Math.round(contentLength / 400));
  }

  const renderedCache = new Map<string, string>();
  const tocCache = new Map<string, TocEntry[]>();
  const readerToc = $derived(tocFor(selectedDoc?.uri));

  function resolveUrl(raw: string, base: string | null): string {
    if (!base || !raw) return raw;
    if (/^(https?:|mailto:|#|data:)/i.test(raw)) return raw;
    try {
      return new URL(raw, base).toString();
    } catch {
      return raw;
    }
  }

  function hasMarkdownBody(doc: DocumentRecord): boolean {
    if (!doc.text_content) return false;
    if (!doc.extracted_html) return true;
    if (
      doc.content_type &&
      doc.content_type !== "at.markpub.markdown" &&
      doc.content_type !== "site.standard.document"
    ) {
      return false;
    }
    return /(^|\n)(#{1,6}\s|```)/.test(doc.text_content);
  }

  function renderBody(doc: DocumentRecord): string {
    const useMarkdown = hasMarkdownBody(doc);
    const cacheKey = `${doc.uri}|${doc.synced_at}|${useMarkdown ? "md" : doc.extracted_html ? "html" : "empty"}`;
    const cached = renderedCache.get(cacheKey);
    if (cached !== undefined) return cached;

    let rawHtml = "";
    if (useMarkdown && doc.text_content) {
      const normalized = doc.text_content.replace(
        /^```([a-zA-Z0-9_-]+):([^\n]+)$/gm,
        (_, lang: string, title: string) =>
          `<div class="code-title">${title.trim()}</div>\n\`\`\`${lang}`
      );
      rawHtml = renderMarkdown(normalized);
    } else if (doc.extracted_html) {
      rawHtml = doc.extracted_html;
    }

    const sanitized = DOMPurify.sanitize(rawHtml, {
      ADD_ATTR: ["target", "rel", "loading"]
    });

    let finalHtml = sanitized;
    if (typeof DOMParser !== "undefined") {
      const parsed = new DOMParser().parseFromString(sanitized, "text/html");
      const base = doc.canonical_url ?? (doc.source_domain ? `https://${doc.source_domain}` : null);
      if (!useMarkdown) {
        for (const pre of parsed.querySelectorAll("pre")) {
          const code = pre.querySelector("code");
          if (!code || code.classList.contains("hljs")) continue;
          const cls = code.getAttribute("class") ?? "";
          const match = cls.match(/language-([\w-]+)/);
          const lang = match ? match[1] : "";
          code.textContent = code.textContent ?? "";
          code.setAttribute("class", `hljs${lang ? ` language-${lang}` : ""}`);
          code.setAttribute("data-lang", lang);
        }
      }
      for (const img of parsed.querySelectorAll("img")) {
        const src = img.getAttribute("src");
        if (src) img.setAttribute("src", resolveUrl(src, base));
        img.setAttribute("loading", "lazy");
      }
      for (const a of parsed.querySelectorAll("a")) {
        const href = a.getAttribute("href");
        if (href) {
          const abs = resolveUrl(href, base);
          a.setAttribute("href", abs);
          if (/^https?:/i.test(abs)) {
            a.setAttribute("target", "_blank");
            a.setAttribute("rel", "noopener noreferrer");
          }
        }
      }
      for (const code of parsed.querySelectorAll("pre > code.language-atomic-answer")) {
        const pre = code.parentElement;
        if (!pre) continue;
        const raw = code.textContent ?? "";
        const [head, points = ""] = raw.split(/\n---\n/);
        const lines = head.split("\n");
        const question = lines
          .find((line) => /^Q[:：]/.test(line))
          ?.replace(/^Q[:：]\s*/, "")
          .trim();
        const answerStart = lines.findIndex((line) => /^A[:：]/.test(line));
        const answer =
          answerStart >= 0
            ? [
                lines[answerStart].replace(/^A[:：]\s*/, ""),
                ...lines.slice(answerStart + 1)
              ]
                .join(" ")
                .trim()
            : "";
        const bullets = points
          .split("\n")
          .map((line) => line.trim())
          .filter((line) => /^[-*]\s+/.test(line))
          .map((line) => line.replace(/^[-*]\s+/, ""));

        const card = parsed.createElement("div");
        card.className = "yomi-summary";
        if (question) {
          const q = parsed.createElement("p");
          q.className = "yomi-summary-q";
          q.textContent = question;
          card.append(q);
        }
        if (answer) {
          const a2 = parsed.createElement("p");
          a2.className = "yomi-summary-a";
          a2.textContent = answer;
          card.append(a2);
        }
        if (bullets.length > 0) {
          const ul = parsed.createElement("ul");
          for (const bullet of bullets) {
            const li = parsed.createElement("li");
            li.textContent = bullet;
            ul.append(li);
          }
          card.append(ul);
        }
        pre.replaceWith(card);
      }
      finalHtml = parsed.body.innerHTML;
    }
    if (typeof DOMParser !== "undefined") {
      const ogDoc = new DOMParser().parseFromString(finalHtml, "text/html");
      for (const p of ogDoc.querySelectorAll("p")) {
        const links = p.querySelectorAll("a");
        if (links.length !== 1) continue;
        const a = links[0];
        const href = a.getAttribute("href") ?? "";
        if (!/^https?:\/\//i.test(href)) continue;
        const text = (p.textContent ?? "").trim();
        if (text !== href && text !== a.textContent?.trim()) continue;
        if (p.children.length !== 1) continue;
        const card = ogDoc.createElement("div");
        card.className = "yomi-og-card";
        card.setAttribute("data-url", href);
        card.innerHTML =
          `<a href="${href.replace(/"/g, "&quot;")}" target="_blank" rel="noopener noreferrer">` +
          `<span class="yomi-og-title">${escapeHtml(href)}</span>` +
          `<span class="yomi-og-url">${escapeHtml(href)}</span>` +
          `</a>`;
        p.replaceWith(card);
      }
      finalHtml = ogDoc.body.innerHTML;
    }
    if (typeof DOMParser !== "undefined") {
      const hlDoc = new DOMParser().parseFromString(finalHtml, "text/html");
      let changed = false;
      for (const code of hlDoc.querySelectorAll("pre > code.hljs[data-lang]")) {
        const lang = code.getAttribute("data-lang") ?? "";
        const text = code.textContent ?? "";
        if (code.querySelector("span.hljs-keyword,span.hljs-string,span.hljs-number,span.hljs-title")) {
          continue;
        }
        code.innerHTML = highlightPlain(text, lang);
        code.removeAttribute("data-lang");
        changed = true;
      }
      if (changed) finalHtml = hlDoc.body.innerHTML;
    }
    const withIds = withHeadingIds(finalHtml);
    finalHtml = withIds.html;
    tocCache.set(doc.uri, withIds.toc);

    renderedCache.set(cacheKey, finalHtml);
    return finalHtml;
  }

  function tocFor(uri: string | null | undefined): TocEntry[] {
    if (!uri) return [];
    return tocCache.get(uri) ?? [];
  }

  function escapeHtml(value: string): string {
    return value
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  async function refreshAccounts() {
    try {
      accounts = await listAccounts();
    } catch {
      accounts = [];
    }
  }

  async function loadMutedActors() {
    try {
      mutedActors = await listMutedActors();
    } catch {
      mutedActors = [];
    }
  }

  async function loadHiddenLabels() {
    try {
      hiddenLabels = await getLabelRules();
    } catch {
      hiddenLabels = [];
    }
  }

  async function updateHiddenLabels(next: string[]) {
    const previous = hiddenLabels;
    hiddenLabels = next;
    try {
      await setLabelRules(next);
      labelRulesStatus = null;
    } catch (err) {
      hiddenLabels = previous;
      labelRulesStatus = formatError(err);
    }
  }

  async function handleCleanupImages() {
    imageCleanupBusy = true;
    imageCleanupStatus = null;
    try {
      const count = await cleanupRemoteImages();
      imageCleanupStatus = i18n.t("settings.imageCleanupResult", { count });
    } catch (err) {
      imageCleanupStatus = i18n.t("settings.imageCleanupFailed", { error: formatError(err) });
    } finally {
      imageCleanupBusy = false;
    }
  }

  async function registerMenuEvents() {
    if (!("__TAURI_INTERNALS__" in window)) return;
    const listeners = await Promise.all([
      listenEvent("menu://refresh", () => void refreshList()),
      listenEvent("menu://settings", () => {
        settingsDialogOpen = true;
        void loadMutedActors();
        void loadHiddenLabels();
      }),
      listenEvent("menu://shortcuts", () => (shortcutsOpen = true)),
      listenEvent("menu://write", () => window.location.assign("/write"))
    ]).catch(() => [] as UnlistenFn[]);
    menuUnlisteners = listeners;
  }

  async function handleUnmute(did: string) {
    try {
      await removeMutedActor(did);
      mutedActors = mutedActors.filter((a) => a.did !== did);
      await refreshList();
    } catch (err) {
      errorMessage = formatError(err);
    }
  }

  async function handleOAuthLogin() {
    loggingIn = true;
    authStatus = i18n.t("auth.browserPending");
    try {
      const account = await loginOAuth(loginHandle.trim(), i18n.locale);
      authStatus = i18n.t("auth.loggedIn", { handle: account.handle });
      await refreshAccounts();
      void syncSubscriptionsAndRefresh();
    } catch (err) {
      authStatus = i18n.t("auth.oauthFailed", { error: formatError(err) });
    } finally {
      loggingIn = false;
    }
  }

  async function handleLogin() {
    const h = loginHandle.trim();
    const p = loginPassword.trim();
    if (!h || !p) return;
    loggingIn = true;
    authStatus = null;
    try {
      const account = await loginAppPassword(h, p);
      loginPassword = "";
      authStatus = i18n.t("auth.loggedIn", { handle: account.handle });
      await refreshAccounts();
      void syncSubscriptionsAndRefresh();
    } catch (err) {
      authStatus = i18n.t("auth.loginFailed", { error: formatError(err) });
    } finally {
      loggingIn = false;
    }
  }

  async function syncSubscriptionsAndRefresh() {
    try {
      await syncSubscriptions();
      await syncReadingState().catch(() => 0);
      await refreshList();
    } catch {
      // No active account or offline: keep the cached feed.
    }
  }

  async function handleSwitchAccount(did: string) {
    try {
      await switchAccount(did);
      authStatus = i18n.t("auth.switched");
      await refreshAccounts();
      await syncReadingState().catch(() => 0);
      void syncSubscriptionsAndRefresh();
      void refreshList();
    } catch (err) {
      authStatus = i18n.t("auth.switchFailed", { error: formatError(err) });
    }
  }

  async function handleLogout(did: string) {
    try {
      await logoutAccount(did);
      authStatus = i18n.t("auth.loggedOut");
      await refreshAccounts();
    } catch (err) {
      authStatus = i18n.t("auth.logoutFailed", { error: formatError(err) });
    }
  }

  function shortDid(did: string): string {
    return did.length > 28 ? `${did.slice(0, 18)}…${did.slice(-6)}` : did;
  }

  onMount(() => {
    const timer = setInterval(() => {
      if (activeAccount && !document.hidden) {
        void syncSubscriptionsAndRefresh();
      }
    }, 5 * 60 * 1000);
    void registerMenuEvents();
    return () => clearInterval(timer);
  });

  onDestroy(() => {
    for (const unlisten of menuUnlisteners) unlisten();
    menuUnlisteners = [];
  });

  onMount(async () => {
    void refreshList();
    void loadHiddenLabels();
    void refreshAccounts().then(() => {
      if (activeAccount) void syncSubscriptionsAndRefresh();
    });
    const params = new URLSearchParams(window.location.search);
    const openUri = params.get("open");
    if (openUri) {
      try {
        const doc = await getDocument(openUri);
        await openDoc(doc);
      } catch (err) {
        errorMessage = formatError(err);
      }
    }
  });
</script>

<svelte:window onkeydown={handleKeydown} />

<div class="flex h-screen flex-col overflow-hidden bg-background text-foreground">
  {#if selectedDoc}
    <!-- Reading Mode (centered, quiet) -->
    <header class="flex h-14 shrink-0 items-center justify-between gap-4 border-b border-border px-6">
      <div class="flex min-w-0 items-center gap-3">
        <Button variant="ghost" size="sm" onclick={backToList}>
          <ArrowLeftIcon data-icon="inline-start" />
          {i18n.t("action.list")}
        </Button>
        <Separator orientation="vertical" class="h-4" />
        <span class="truncate text-xs text-muted-foreground tabular-nums">
          {selectedDoc.source_domain ?? i18n.t("common.unknown")}{#if selectedDoc.content_length > 0} · {i18n.t("common.minutes", { count: estimateMinutes(selectedDoc.content_length) })}{/if}
        </span>
      </div>

      <div class="flex shrink-0 items-center gap-2">
        <div class="flex items-center gap-1">
          <Input
            type="search"
            placeholder={i18n.t("reader.findPlaceholder")}
            class="h-8 w-40 text-xs"
            bind:value={readerFindQuery}
            oninput={() => applyReaderFind()}
            onkeydown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                stepReaderFind(e.shiftKey ? -1 : 1);
              } else if (e.key === "Escape") {
                readerFindQuery = "";
                applyReaderFind();
              }
            }}
          />
          {#if readerFindQuery.trim()}
            <span class="w-10 text-center text-xs text-muted-foreground tabular-nums">
              {readerFindCount > 0 ? `${readerFindIndex + 1}/${readerFindCount}` : "0"}
            </span>
          {/if}
        </div>
        <Button
          variant={selectedDoc.is_read ? "secondary" : "outline"}
          size="sm"
          onclick={toggleRead}
        >
          <CheckIcon data-icon="inline-start" />
          {selectedDoc.is_read ? i18n.t("reader.markedRead") : i18n.t("reader.markRead")}
        </Button>

        <Button
          variant={selectedDoc.is_bookmarked ? "default" : "outline"}
          size="sm"
          onclick={handleBookmarkClick}
        >
          <BookmarkIcon data-icon="inline-start" />
          {selectedDoc.is_bookmarked ? i18n.t("reader.saved") : i18n.t("reader.bookmark")}
        </Button>

        {#if selectedDoc.canonical_url}
          <Button
            variant="ghost"
            size="sm"
            class="size-8 p-0"
            disabled={extractingReader}
            aria-label={extractingReader ? i18n.t("reader.extracting") : i18n.t("reader.fetchBody")}
            title={extractingReader ? i18n.t("reader.extracting") : i18n.t("reader.fetchBody")}
            onclick={() => void handleFetchReader()}
          >
            <RefreshCwIcon class={cn("size-4", extractingReader && "animate-spin")} />
          </Button>
          <Button
            variant="ghost"
            size="sm"
            class="size-8 p-0"
            aria-label={i18n.t("reader.openOriginal")}
            title={i18n.t("reader.openOriginal")}
            onclick={() => {
              if (selectedDoc?.canonical_url) {
                void openUrl(selectedDoc.canonical_url);
              }
            }}
          >
            <ExternalLinkIcon class="size-4" />
          </Button>
        {/if}
        <Button
          variant="ghost"
          size="sm"
          class="size-8 p-0"
          aria-label={i18n.t("reader.print")}
          title={i18n.t("reader.print")}
          onclick={() => {
            import("@tauri-apps/api/core")
              .then(({ invoke }) => invoke("app_print"))
              .catch(() => window.print());
          }}
        >
          <PrinterIcon class="size-4" />
        </Button>
      </div>
    </header>

    <div class="h-0.5 w-full bg-border/40" aria-hidden="true">
      <div
        class="h-full w-full origin-left bg-primary transition-transform duration-150"
        style="transform: scaleX({scrollProgress})"
      ></div>
    </div>

    <main
      bind:this={readerPane}
      onscroll={handleScroll}
      class="flex-1 overflow-y-auto"
    >
      <div class="mx-auto flex max-w-[86rem] gap-10 px-10 py-14">
        <article class="flex min-w-0 max-w-5xl flex-1 flex-col gap-6">
        <div class="flex flex-col gap-3">
          <div class="flex flex-wrap items-center gap-2 text-xs text-muted-foreground tabular-nums">
            <span>{formatDate(selectedDoc.published_at)}</span>
            {#if selectedDoc.author_handle}
              <span>·</span>
              <a
                href="/author/{encodeURIComponent(selectedDoc.author_did)}"
                class="font-medium text-foreground/80 underline-offset-4 hover:underline"
              >
                @{selectedDoc.author_handle}
              </a>
            {:else if selectedDoc.author_did}
              <span>·</span>
              <a
                href="/author/{encodeURIComponent(selectedDoc.author_did)}"
                class="text-muted-foreground underline-offset-4 hover:text-foreground hover:underline"
              >
                {i18n.t("reader.authorProfile")}
              </a>
            {/if}
            {#if selectedDoc.lang}
              <span class="font-mono text-[11px] text-muted-foreground/80">{selectedDoc.lang}</span>
            {/if}
            {#each selectedLabels as label (label)}
              <Badge variant="outline" class="rounded-md px-1.5 py-0 text-[11px]">{label}</Badge>
            {/each}
            {#if selectedDoc.bookmarked_at}
              <span class="inline-flex items-center gap-1">
                <BookmarkIcon class="size-3 fill-current text-primary" />
                {i18n.t("common.savedOn", { date: formatDate(selectedDoc.bookmarked_at) })}
              </span>
            {/if}
          </div>

          <h1 class="text-balance text-5xl font-bold leading-tight tracking-[-0.02em]">
            {selectedDoc.title}
          </h1>

          {#if selectedDoc.description}
            <p class="text-[15px] leading-relaxed text-muted-foreground">
              {selectedDoc.description}
            </p>
          {/if}
        </div>

        {#if coverSrc || selectedDoc?.cover_image_url}
          <img
            src={coverSrc ?? selectedDoc.cover_image_url}
            alt={selectedDoc.title}
            class="aspect-[1.91/1] w-full rounded-lg object-cover"
            loading="lazy"
          />
        {/if}

        <Separator />

        <div class="relative">
          <div
            class={cn(
              selectedHiddenByLabel &&
                themeStore.labelMode === "blur" &&
                "pointer-events-none max-h-72 select-none overflow-hidden blur-md",
              selectedHiddenByLabel &&
                themeStore.labelMode === "hide" &&
                "pointer-events-none invisible h-0 overflow-hidden"
            )}
          >
            {#if selectedDoc.extracted_html || selectedDoc.text_content}
              <div class="prose-yomi">
                {@html renderBody(selectedDoc)}
              </div>
            {:else}
              <div class="py-10">
                <Empty.Root>
                  <Empty.Header>
                    <Empty.Media variant="icon">
                      <BookOpenIcon />
                    </Empty.Media>
                    <Empty.Title>{i18n.t("reader.noBodyTitle")}</Empty.Title>
                    <Empty.Description>
                      {i18n.t("reader.noBodyDescription")}
                    </Empty.Description>
                  </Empty.Header>
                  {#if selectedDoc.canonical_url}
                    <Empty.Content>
                      {#if extractError}
                        <p class="mb-3 max-w-md text-center text-xs text-muted-foreground">
                          {extractError}
                        </p>
                      {/if}
                      <div class="flex flex-wrap items-center justify-center gap-2">
                        <Button
                          variant="default"
                          size="sm"
                          disabled={extractingReader}
                          onclick={() => void handleFetchReader()}
                        >
                          <RefreshCwIcon data-icon="inline-start" />
                          {extractingReader ? i18n.t("reader.fetching") : i18n.t("reader.fetchBody")}
                        </Button>
                        <Button
                          variant="outline"
                          size="sm"
                          onclick={() => {
                            if (selectedDoc?.canonical_url) {
                              void openUrl(selectedDoc.canonical_url);
                            }
                          }}
                        >
                          <ExternalLinkIcon data-icon="inline-start" />
                          {i18n.t("reader.openOriginal")}
                        </Button>
                      </div>
                    </Empty.Content>
                  {/if}
                </Empty.Root>
              </div>
            {/if}
          </div>
          {#if selectedHiddenByLabel}
            <div
              class={cn(
                "flex flex-col items-center justify-center gap-2 rounded-lg border border-border bg-muted/30 p-8 text-center",
                themeStore.labelMode === "blur" && "absolute inset-0 bg-background/60"
              )}
            >
              <p class="text-sm text-muted-foreground">
                {i18n.t("reader.contentLabel", { labels: selectedLabels.join(", ") })}
              </p>
              <Button size="sm" variant="outline" onclick={() => (readerRevealed = true)}>
                {i18n.t("reader.reveal")}
              </Button>
            </div>
          {/if}
        </div>

        {#if parseTags(selectedDoc.tags_json).length > 0}
          <Separator />
          <div class="flex flex-wrap gap-2">
            {#each parseTags(selectedDoc.tags_json) as tag (tag)}
              <button
                type="button"
                class="transition-opacity hover:opacity-75"
                onclick={() => {
                  searchQuery = tag;
                  activeTab = "discover";
                  backToList();
                  void refreshList();
                }}
              >
                <Badge variant="outline" class="rounded-md px-1.5 py-0 text-[11px]">#{tag}</Badge>
              </button>
            {/each}
          </div>
        {/if}
      </article>
      {#if readerToc.length > 0}
        <aside class="hidden w-56 shrink-0 lg:block">
          <nav class="sticky top-6 flex flex-col gap-1.5 text-xs" aria-label={i18n.t("reader.toc")}>
            <span class="mb-1 font-medium text-muted-foreground">{i18n.t("reader.toc")}</span>
            {#each readerToc as entry (entry.id)}
              <a
                href={`#${entry.id}`}
                class={cn(
                  "truncate text-muted-foreground underline-offset-4 hover:text-foreground hover:underline",
                  entry.level === 3 && "pl-3"
                )}
              >
                {entry.text}
              </a>
            {/each}
          </nav>
        </aside>
      {/if}
      </div>
    </main>
  {:else}
    <!-- Library / List Mode (wide, scannable, centered) -->
    <header class="flex h-16 shrink-0 items-center justify-between gap-4 border-b border-border px-6">
      <div class="flex items-center gap-2.5">
        <img src="/favicon.png" alt="Yomi" class="size-8 rounded-md dark:invert" />
        <span class="text-base font-medium">Yomi</span>
      </div>

      <Tabs.Root
        bind:value={activeTab}
        onValueChange={() => {
          void refreshList();
        }}
      >
        <Tabs.List>
          <Tabs.Trigger value="following">{i18n.t("tab.following")}</Tabs.Trigger>
          <Tabs.Trigger value="discover">{i18n.t("tab.discover")}</Tabs.Trigger>
          <Tabs.Trigger value="unread">{i18n.t("tab.unread")}</Tabs.Trigger>
          <Tabs.Trigger value="bookmarked">{i18n.t("tab.bookmarked")}</Tabs.Trigger>
        </Tabs.List>
      </Tabs.Root>

      <div class="flex items-center gap-2">
        <Button
          variant="ghost"
          size="sm"
          class="size-8 p-0"
          aria-label={i18n.t("settings.title")}
          title={i18n.t("settings.title")}
          onclick={() => {
            settingsDialogOpen = true;
            void loadMutedActors();
            void loadHiddenLabels();
          }}
        >
          <SettingsIcon class="size-4" />
        </Button>
        <Button variant="default" size="sm" href="/write">
          <PenLineIcon data-icon="inline-start" />
          {i18n.t("action.write")}
        </Button>
        <Button
          variant="secondary"
          size="sm"
          onclick={() => {
            authStatus = null;
            accountDialogOpen = true;
          }}
        >
          {activeAccount ? `@${activeAccount.handle}` : i18n.t("action.login")}
        </Button>
      </div>
    </header>

    <main class="flex-1 overflow-y-auto">
      <div class="mx-auto flex max-w-5xl flex-col gap-6 px-8 py-10">
        <div class="flex flex-wrap items-center justify-between gap-4">
          <div class="flex items-baseline gap-2.5">
            <h1 class="text-xl font-medium">
              {activeTab === "following"
                ? i18n.t("tab.following")
                : activeTab === "discover"
                  ? i18n.t("tab.discover")
                  : activeTab === "unread"
                    ? i18n.t("tab.unread")
                    : i18n.t("tab.bookmarked")}
            </h1>
            <span class="text-xs text-muted-foreground tabular-nums">
              {i18n.t("common.count", { count: visibleDocuments.length })}
            </span>
          </div>

          <div class="flex w-full flex-wrap items-center justify-end gap-2 sm:w-auto">
            <Button
              variant="ghost"
              size="sm"
              disabled={fetchingDiscover}
              onclick={() => void handleFetchDiscover()}
            >
              <CompassIcon data-icon="inline-start" />
              {fetchingDiscover ? i18n.t("reader.fetching") : i18n.t("action.refresh")}
            </Button>
            <Button variant="ghost" size="sm" onclick={() => (syncDialogOpen = true)}>
              <SearchIcon data-icon="inline-start" />
              {i18n.t("action.addAuthor")}
            </Button>
            <Button variant="ghost" size="sm" onclick={handleRandom}>
              <ShuffleIcon data-icon="inline-start" />
              {i18n.t("action.random")}
            </Button>
            <Select.Root
              type="single"
              bind:value={langFilter}
              onValueChange={() => void refreshList()}
            >
              <Select.Trigger size="sm" class="w-40" aria-label={i18n.t("lang.filter")}>
                {langLabel}
              </Select.Trigger>
              <Select.Content>
                <Select.Group>
                  {#each LANG_OPTIONS as opt (opt.value)}
                    <Select.Item
                      value={opt.value}
                      label={opt.value === "all" ? i18n.t("lang.all") : opt.label}
                    >
                      {opt.value === "all" ? i18n.t("lang.all") : opt.label}
                    </Select.Item>
                  {/each}
                </Select.Group>
              </Select.Content>
            </Select.Root>
            <form
              class="flex w-full max-w-xs items-center gap-2 sm:w-64"
              onsubmit={(e) => {
                e.preventDefault();
                void refreshList();
              }}
            >
              <div class="relative flex-1">
                <SearchIcon
                  class="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground"
                />
                <Input
                  type="search"
                  placeholder={i18n.t("list.searchPlaceholder")}
                  class="pl-8"
                  bind:value={searchQuery}
                />
              </div>
              <Button type="submit" variant="secondary" size="sm">{i18n.t("action.search")}</Button>
            </form>
          </div>
        </div>

        {#if activeTab === "discover"}
          <div class="flex flex-nowrap gap-1.5 overflow-x-auto pb-1">
            {#each DISCOVER_CATEGORIES as cat (cat.key)}
              <Button
                variant={searchQuery === cat.query ? "default" : "outline"}
                size="sm"
                class="h-7 shrink-0 px-2.5 text-xs"
                onclick={() => {
                  searchQuery = cat.query;
                  void refreshList();
                }}
              >
                {i18n.t(`category.${cat.key}`)}
              </Button>
            {/each}
          </div>
        {/if}

        {#if discoverNotice}
          <Alert.Root>
            <Alert.Description>{discoverNotice}</Alert.Description>
          </Alert.Root>
        {/if}

        {#if errorMessage}
          <Alert.Root variant="destructive">
            <CircleAlertIcon />
            <Alert.Title>{i18n.t("list.loadError")}</Alert.Title>
            <Alert.Description>{errorMessage}</Alert.Description>
          </Alert.Root>
        {:else if loading && documents.length === 0}
          <div class="flex flex-col gap-4">
            {#each [1, 2, 3] as n (n)}
              <div class="flex flex-col gap-2 rounded-lg border border-border bg-card p-5">
                <Skeleton class="h-5 w-2/3" />
                <Skeleton class="h-4 w-full" />
                <Skeleton class="h-3 w-1/4" />
              </div>
            {/each}
          </div>
        {:else if visibleDocuments.length === 0}
          <div class="py-12">
            <Empty.Root>
              <Empty.Header>
                <Empty.Media variant="icon">
                  <BookOpenIcon />
                </Empty.Media>
                <Empty.Title>{i18n.t("list.emptyTitle")}</Empty.Title>
                <Empty.Description>{i18n.t("list.emptyDescription")}</Empty.Description>
              </Empty.Header>
            </Empty.Root>
          </div>
        {:else}
          {#if searchNotice}
            <p class="text-xs text-muted-foreground">{searchNotice}</p>
          {/if}
          <ul class="flex flex-col divide-y divide-border border-t border-b border-border">
            {#each visibleDocuments as doc (doc.uri)}
              <li>
                <button
                  type="button"
                  class="flex w-full flex-col gap-1.5 px-2 py-5 text-left transition-colors hover:bg-accent/50"
                  onclick={() => void openDoc(doc)}
                >
                  <div class="flex items-start justify-between gap-4">
                    <div class="flex min-w-0 flex-1 items-start">
                      <h2
                        class={cn(
                          "line-clamp-2 text-base font-medium leading-snug",
                          doc.is_read && "font-normal text-muted-foreground"
                        )}
                      >
                        {doc.title}
                      </h2>
                    </div>

                    <div class="flex shrink-0 items-center gap-2 pt-0.5 text-xs text-muted-foreground tabular-nums">
                      <span>{formatDate(doc.published_at)}</span>
                      {#if doc.is_bookmarked}
                        <BookmarkIcon class="size-4 fill-current text-primary" />
                      {/if}
                    </div>
                  </div>

                  {#if doc.description}
                    <p class="line-clamp-2 text-sm leading-relaxed text-muted-foreground">
                      {doc.description}
                    </p>
                  {/if}

                  <div class="flex flex-wrap items-center gap-2 text-xs text-muted-foreground tabular-nums">
                    <span class="font-medium text-foreground/75">
                      {doc.source_domain ?? i18n.t("common.unknown")}
                    </span>
                    {#if doc.author_handle}
                      <span>·</span>
                      <span>@{doc.author_handle}</span>
                    {/if}
                    {#if doc.content_length > 0}
                      <span>·</span>
                      <span>{i18n.t("common.minutes", { count: estimateMinutes(doc.content_length) })}</span>
                    {/if}
                    {#if doc.lang}
                      <span class="font-mono text-[11px] text-muted-foreground/80">{doc.lang}</span>
                    {/if}
                    {#if activeTab === "bookmarked" && doc.bookmarked_at}
                      <span>· {i18n.t("common.savedOn", { date: formatDate(doc.bookmarked_at) })}</span>
                    {/if}
                  </div>
                </button>
              </li>
            {/each}
          </ul>
          {#if hasMore}
            <div class="flex justify-center pt-2">
              <Button
                type="button"
                variant="outline"
                size="sm"
                disabled={loadingMore}
                onclick={() => void loadMore()}
              >
                {loadingMore ? i18n.t("list.loadingMore") : i18n.t("list.loadMore")}
              </Button>
            </div>
          {/if}
        {/if}
      </div>
    </main>
  {/if}
</div>

<AlertDialog.Root bind:open={confirmRemoveBookmarkOpen}>
  <AlertDialog.Content>
    <AlertDialog.Header>
      <AlertDialog.Title>{i18n.t("bookmark.removeTitle")}</AlertDialog.Title>
      <AlertDialog.Description>
        {i18n.t("bookmark.removeDescription", { title: selectedDoc?.title ?? "" })}
      </AlertDialog.Description>
    </AlertDialog.Header>
    <AlertDialog.Footer>
      <AlertDialog.Cancel>{i18n.t("bookmark.cancel")}</AlertDialog.Cancel>
      <AlertDialog.Action onclick={confirmRemoveBookmark}>{i18n.t("bookmark.removeConfirm")}</AlertDialog.Action>
    </AlertDialog.Footer>
  </AlertDialog.Content>
</AlertDialog.Root>

<Dialog.Root bind:open={accountDialogOpen}>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>{i18n.t("account.title")}</Dialog.Title>
      <Dialog.Description>
        {i18n.t("account.description")}
      </Dialog.Description>
    </Dialog.Header>

    <div class="flex flex-col gap-4">
      {#if accounts.length > 0}
        <div class="flex flex-col gap-1.5">
          {#each accounts as acc (acc.did)}
            <div
              class={cn(
                "flex items-center gap-2.5 rounded-lg border px-3 py-2",
                acc.is_active ? "border-border bg-accent/50" : "border-transparent"
              )}
            >
              <div
                class="flex size-8 shrink-0 items-center justify-center rounded-full bg-primary/10 text-xs font-medium text-primary"
              >
                {acc.handle.slice(0, 1).toUpperCase() || "Y"}
              </div>
              <div class="min-w-0 flex-1 leading-tight">
                <div class="truncate text-sm font-medium">@{acc.handle}</div>
                <div class="truncate text-xs text-muted-foreground">{shortDid(acc.did)}</div>
              </div>
              {#if acc.is_active}
                <span class="flex shrink-0 items-center gap-1.5 text-xs text-muted-foreground">
                  <span class="size-1.5 rounded-full bg-primary"></span>
                  {i18n.t("account.active")}
                </span>
              {:else}
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  onclick={() => void handleSwitchAccount(acc.did)}
                >
                  {i18n.t("account.switch")}
                </Button>
              {/if}
              <Button
                type="button"
                variant="ghost"
                size="sm"
                onclick={() => void handleLogout(acc.did)}
              >
                {i18n.t("account.remove")}
              </Button>
            </div>
          {/each}
        </div>

        <Separator />
      {/if}

      <div class="flex flex-col gap-3">
        <Input
          placeholder={i18n.t("account.handlePlaceholder")}
          autocapitalize="none"
          autocorrect="off"
          autocomplete="off"
          spellcheck={false}
          bind:value={loginHandle}
        />
        <Button
          type="button"
          class="w-full"
          onclick={() => void handleOAuthLogin()}
        >
          {loggingIn ? i18n.t("account.oauthRetry") : i18n.t("account.oauthLogin")}
        </Button>

        <div class="flex justify-center">
          <button
            type="button"
            class="text-xs text-muted-foreground underline-offset-4 hover:text-foreground hover:underline"
            onclick={() => (showAppPassword = !showAppPassword)}
          >
            {showAppPassword ? i18n.t("account.hideAppPassword") : i18n.t("account.showAppPassword")}
          </button>
        </div>

        {#if showAppPassword}
          <form
            class="flex flex-col gap-2.5 rounded-lg border border-border bg-card p-3"
            onsubmit={(e) => {
              e.preventDefault();
              void handleLogin();
            }}
          >
            <Input
              type="password"
              placeholder="App Password (xxxx-xxxx-xxxx-xxxx)"
              bind:value={loginPassword}
            />
            <Button type="submit" variant="secondary" class="w-full" disabled={loggingIn}>
              {loggingIn ? i18n.t("account.loggingIn") : i18n.t("account.appPasswordLogin")}
            </Button>
          </form>
        {/if}

        {#if authStatus}
          <p class="text-xs text-muted-foreground">{authStatus}</p>
        {/if}
      </div>
    </div>
  </Dialog.Content>
</Dialog.Root>

<Dialog.Root bind:open={syncDialogOpen}>
  <Dialog.Content>
    <Dialog.Header>
      <Dialog.Title>{i18n.t("sync.title")}</Dialog.Title>
      <Dialog.Description>
        {i18n.t("sync.description")}
      </Dialog.Description>
    </Dialog.Header>

    <form
      class="flex flex-col gap-3"
      onsubmit={(e) => {
        e.preventDefault();
        void handleSync();
      }}
    >
      <div class="flex items-center gap-2">
        <Input
          placeholder={i18n.t("sync.placeholder")}
          autocapitalize="none"
          autocorrect="off"
          autocomplete="off"
          spellcheck={false}
          bind:value={syncHandle}
        />
        <Button
          type="button"
          variant="secondary"
          disabled={searchingActors}
          onclick={() => void handleSearchActors()}
        >
          <SearchIcon data-icon="inline-start" />
          {searchingActors ? i18n.t("sync.searching") : i18n.t("sync.find")}
        </Button>
      </div>

      {#if actorResults.length > 0}
        <ul class="flex max-h-56 flex-col divide-y divide-border overflow-y-auto rounded-md border border-border">
          {#each actorResults as actor (actor.did)}
            <li class="flex items-center justify-between gap-3 px-3 py-2">
              <div class="min-w-0 flex-1">
                <p class="truncate text-sm font-medium">
                  {actor.display_name || actor.handle}
                </p>
                <p class="truncate text-xs text-muted-foreground">@{actor.handle}</p>
              </div>
              <Button
                type="button"
                variant="outline"
                size="sm"
                disabled={syncing}
                onclick={() => void handleSync(actor.did)}
              >
                {i18n.t("sync.syncOne")}
              </Button>
            </li>
          {/each}
        </ul>
      {/if}

      {#if syncStatus}
        <p class="text-sm text-muted-foreground">{syncStatus}</p>
      {/if}
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (syncDialogOpen = false)}>
          {i18n.t("sync.close")}
        </Button>
        <Button type="submit" disabled={syncing}>
          <RefreshCwIcon data-icon="inline-start" />
          {syncing ? i18n.t("sync.syncing") : i18n.t("sync.sync")}
        </Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>

<!-- Settings Dialog -->
<Dialog.Root bind:open={settingsDialogOpen}>
  <Dialog.Content class="max-h-[85vh] overflow-y-auto sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>{i18n.t("settings.title")}</Dialog.Title>
      <Dialog.Description>{i18n.t("settings.description")}</Dialog.Description>
    </Dialog.Header>

    <div class="flex flex-col gap-5 py-2">
      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-muted-foreground">{i18n.t("settings.theme")}</span>
        <Tabs.Root
          value={themeStore.mode}
          onValueChange={(v) => themeStore.set(v as ThemeMode)}
        >
          <Tabs.List class="grid w-full grid-cols-3">
            <Tabs.Trigger value="system">{i18n.t("settings.system")}</Tabs.Trigger>
            <Tabs.Trigger value="light">{i18n.t("settings.light")}</Tabs.Trigger>
            <Tabs.Trigger value="dark">{i18n.t("settings.dark")}</Tabs.Trigger>
          </Tabs.List>
        </Tabs.Root>
      </div>

      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-muted-foreground">{i18n.t("settings.accent")}</span>
        <Select.Root
          type="single"
          value={themeStore.accent}
          onValueChange={(v) => {
            if (v) themeStore.setAccent(v as AccentColor);
          }}
        >
          <Select.Trigger class="w-full" aria-label={i18n.t("settings.accentAria")}>
            {i18n.t(`accent.${themeStore.accent}`)}
          </Select.Trigger>
          <Select.Content>
            <Select.Group>
              {#each ACCENT_OPTIONS as opt (opt.value)}
                <Select.Item value={opt.value} label={i18n.t(`accent.${opt.value}`)}>
                  {i18n.t(`accent.${opt.value}`)}
                </Select.Item>
              {/each}
            </Select.Group>
          </Select.Content>
        </Select.Root>
      </div>

      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-muted-foreground">{i18n.t("settings.font")}</span>
        <Select.Root
          type="single"
          value={themeStore.fontFamily}
          onValueChange={(v) => {
            if (v) themeStore.setFontFamily(v as ReadingFont);
          }}
        >
          <Select.Trigger class="w-full" aria-label={i18n.t("settings.fontAria")}>
            {i18n.t(`font.${themeStore.fontFamily}`)}
          </Select.Trigger>
          <Select.Content>
            <Select.Group>
              {#each FONT_OPTIONS as opt (opt.value)}
                <Select.Item value={opt.value} label={i18n.t(`font.${opt.value}`)}>
                  {i18n.t(`font.${opt.value}`)}
                </Select.Item>
              {/each}
            </Select.Group>
          </Select.Content>
        </Select.Root>
      </div>

      <Field.Field>
        <div class="flex items-center justify-between">
          <Field.FieldLabel
            for="settings-font-size"
            class="text-xs font-medium text-muted-foreground"
          >
            {i18n.t("settings.fontSize")}
          </Field.FieldLabel>
          <span class="text-xs text-muted-foreground tabular-nums">
            {themeStore.fontSize}px
          </span>
        </div>
        <Slider
          id="settings-font-size"
          type="single"
          min={14}
          max={24}
          step={1}
          value={themeStore.fontSize}
          onValueChange={(value) => {
            if (typeof value === "number") {
              themeStore.setFontSize(value);
            }
          }}
          aria-label={i18n.t("settings.fontSizeAria")}
        />
      </Field.Field>

      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-muted-foreground">{i18n.t("settings.labels")}</span>
        <Select.Root
          type="single"
          value={themeStore.labelMode}
          onValueChange={(v) => {
            if (v) themeStore.setLabelMode(v as LabelMode);
          }}
        >
          <Select.Trigger class="w-full" aria-label={i18n.t("settings.labelsAria")}>
            {i18n.t(`label.${themeStore.labelMode}`)}
          </Select.Trigger>
          <Select.Content>
            <Select.Group>
              {#each LABEL_MODE_OPTIONS as opt (opt.value)}
                <Select.Item value={opt.value} label={i18n.t(`label.${opt.value}`)}>
                  {i18n.t(`label.${opt.value}`)}
                </Select.Item>
              {/each}
            </Select.Group>
          </Select.Content>
        </Select.Root>
      </div>

      <Field.FieldGroup class="gap-2">
        <Field.Field>
          <Field.FieldLabel
            for="settings-hidden-labels"
            class="text-xs font-medium text-muted-foreground"
          >
            {i18n.t("settings.hiddenLabels")}
          </Field.FieldLabel>
          <Field.FieldDescription class="text-xs">
            {i18n.t("settings.hiddenLabelsDescription")}
          </Field.FieldDescription>
          <ToggleGroup.Root
            type="multiple"
            value={hiddenLabels}
            onValueChange={(next) => {
              if (Array.isArray(next)) void updateHiddenLabels(next.map(String));
            }}
            spacing={1}
            variant="outline"
            class="flex-wrap"
            aria-labelledby="settings-hidden-labels"
          >
            {#each SENSITIVE_LABEL_OPTIONS as label (label)}
              <ToggleGroup.Item value={label} size="sm" class="h-7 px-2.5 text-xs">
                {label}
              </ToggleGroup.Item>
            {/each}
          </ToggleGroup.Root>
          {#if labelRulesStatus}
            <Field.FieldError class="text-xs">{labelRulesStatus}</Field.FieldError>
          {/if}
        </Field.Field>
      </Field.FieldGroup>

      <Field.FieldGroup class="gap-3">
        <Field.Field orientation="horizontal" class="justify-between">
          <Field.FieldLabel for="settings-background-sync" class="font-normal">
            {i18n.t("settings.backgroundSync")}
          </Field.FieldLabel>
          <Switch
            id="settings-background-sync"
            checked={backgroundStore.backgroundSync}
            onCheckedChange={(checked) =>
              backgroundStore.setBackgroundSync(checked)}
          />
        </Field.Field>
        <Field.Field orientation="horizontal" class="justify-between">
          <Field.FieldLabel for="settings-notify-new" class="font-normal">
            {i18n.t("settings.notifyNew")}
          </Field.FieldLabel>
          <Switch
            id="settings-notify-new"
            checked={backgroundStore.notifyNew}
            onCheckedChange={(checked) => backgroundStore.setNotifyNew(checked)}
          />
        </Field.Field>
      </Field.FieldGroup>

      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-muted-foreground">{i18n.t("settings.images")}</span>
        <div class="flex items-center gap-2">
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={imageCleanupBusy}
            onclick={() => void handleCleanupImages()}
          >
            {#if imageCleanupBusy}
              <Spinner data-icon="inline-start" />
            {/if}
            {i18n.t("settings.imageCleanup")}
          </Button>
        </div>
        {#if imageCleanupStatus}
          <p class="text-xs text-muted-foreground">{imageCleanupStatus}</p>
        {/if}
      </div>

      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-muted-foreground">{i18n.t("settings.muted")}</span>
        {#if mutedActors.length === 0}
          <p class="text-xs text-muted-foreground">{i18n.t("settings.mutedEmpty")}</p>
        {:else}
          <ul class="flex flex-col divide-y divide-border rounded-md border border-border">
            {#each mutedActors as actor (actor.did)}
              <li class="flex items-center justify-between gap-2 px-3 py-2">
                <span class="truncate text-xs">
                  {actor.handle ? `@${actor.handle}` : actor.did}
                </span>
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  class="h-7 shrink-0 px-2 text-xs"
                  onclick={() => void handleUnmute(actor.did)}
                >
                  {i18n.t("settings.unmute")}
                </Button>
              </li>
            {/each}
          </ul>
        {/if}
      </div>

      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-muted-foreground">{i18n.t("settings.language")}</span>
        <Select.Root
          type="single"
          value={i18n.locale}
          onValueChange={(v) => i18n.set(v as Locale)}
        >
          <Select.Trigger class="w-full" aria-label={i18n.t("settings.languageAria")}>
            {LOCALE_OPTIONS.find((o) => o.value === i18n.locale)?.label ?? i18n.locale}
          </Select.Trigger>
          <Select.Content>
            <Select.Group>
              {#each LOCALE_OPTIONS as opt (opt.value)}
                <Select.Item value={opt.value} label={opt.label}>
                  {opt.label}
                </Select.Item>
              {/each}
            </Select.Group>
          </Select.Content>
        </Select.Root>
      </div>

      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-muted-foreground">{i18n.t("settings.export")}</span>
        <div class="flex flex-wrap gap-2">
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={transferring}
            onclick={() => void handleExport("zip")}
          >
            Markdown ZIP
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={transferring}
            onclick={() => void handleExport("json")}
          >
            JSON
          </Button>
        </div>
      </div>

      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-muted-foreground">{i18n.t("settings.import")}</span>
        <div class="flex flex-wrap items-center gap-2">
          <Select.Root
            type="single"
            value={transferSource}
            onValueChange={(v) => {
              if (v) transferSource = v;
            }}
          >
            <Select.Trigger size="sm" class="w-36 text-xs" aria-label={i18n.t("settings.importSource")}>
              {transferSource}
            </Select.Trigger>
            <Select.Content>
              <Select.Group>
                <Select.Item value="markdown" label="Markdown">Markdown</Select.Item>
                <Select.Item value="wordpress" label="WordPress WXR">WordPress WXR</Select.Item>
                <Select.Item value="rss" label="RSS">RSS</Select.Item>
                <Select.Item value="atom" label="Atom">Atom</Select.Item>
                <Select.Item value="whitewind" label="WhiteWind">WhiteWind</Select.Item>
              </Select.Group>
            </Select.Content>
          </Select.Root>
          {#if transferSource !== "whitewind"}
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={transferring}
              onclick={() => void handlePickImportFile()}
            >
              {i18n.t("settings.importBrowse")}
            </Button>
          {/if}
          <Input
            placeholder={i18n.t("settings.importPlaceholder")}
            class="h-8 min-w-0 flex-1 text-xs"
            bind:value={transferPath}
          />
          <Button
            type="button"
            size="sm"
            disabled={transferring || !transferPath.trim()}
            onclick={() => void handleImport()}
          >
            {i18n.t("settings.importAction")}
          </Button>
        </div>
        {#if transferStatus}
          <p class="break-all text-xs text-muted-foreground">{transferStatus}</p>
        {/if}
      </div>
    </div>

    <Dialog.Footer>
      <Button type="button" variant="outline" onclick={() => (settingsDialogOpen = false)}>
        {i18n.t("action.close")}
      </Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>

<Dialog.Root bind:open={shortcutsOpen}>
  <Dialog.Content class="sm:max-w-sm">
    <Dialog.Header>
      <Dialog.Title>{i18n.t("shortcuts.title")}</Dialog.Title>
    </Dialog.Header>
    <ul class="flex flex-col gap-2 py-2 text-sm">
      {#each SHORTCUTS as item (item.keys)}
        <li class="flex items-center justify-between gap-3">
          <span class="text-muted-foreground">{i18n.t(item.label)}</span>
          <kbd class="rounded border border-border bg-muted px-1.5 py-0.5 font-mono text-xs">
            {item.keys}
          </kbd>
        </li>
      {/each}
    </ul>
    <Dialog.Footer>
      <Button type="button" variant="outline" onclick={() => (shortcutsOpen = false)}>
        {i18n.t("action.close")}
      </Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
