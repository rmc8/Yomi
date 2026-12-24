import { tick } from "svelte";
import { listen as listenEvent } from "@tauri-apps/api/event";
import { i18n } from "#lib/i18n.svelte";
import { hasSensitiveLabel, parseLabels } from "#lib/labels";
import { themeStore } from "#lib/theme.svelte";
import {
  discoverSearch,
  fetchDiscover,
  fetchReader,
  formatError,
  getDocument,
  getLabelRules,
  listAccounts,
  listDocuments,
  listMutedActors,
  randomDocument,
  removeMutedActor,
  searchDocuments,
  setBookmark,
  setLabelRules,
  setRead,
  setScrollPosition,
  syncReadingState,
  syncSubscriptions
} from "#lib/api";
import type { AccountSummary, DocumentFilter, DocumentRecord, MutedActor } from "#lib/types";
import { createCachedImageLoader } from "#lib/image-loader";
import {
  applyReaderFind,
  clearReaderFind,
  createReaderRenderer,
  hydrateReaderImages,
  stepReaderFind as moveReaderFind
} from "#lib/reader";

type UnlistenFn = () => void;

const SUPPORTED_LANGS = new Set(["ja", "en", "ko", "es", "pt", "fr", "de"]);
const LIST_PAGE_SIZE = 200;

function detectDefaultLang(): string {
  if (typeof navigator === "undefined") return "all";
  const code = navigator.language?.slice(0, 2).toLowerCase();
  return code && SUPPORTED_LANGS.has(code) ? code : "all";
}

export class ReaderState {
  documents = $state<DocumentRecord[]>([]);
  selectedUri = $state<string | null>(null);
  activeTab = $state<"following" | "discover" | "unread" | "bookmarked">("following");
  langFilter = $state<string>(detectDefaultLang());
  searchQuery = $state("");
  loading = $state(false);
  errorMessage = $state<string | null>(null);
  hasMore = $state(false);
  loadingMore = $state(false);
  confirmRemoveBookmarkOpen = $state(false);
  syncDialogOpen = $state(false);
  fetchingDiscover = $state(false);
  discoverNotice = $state<string | null>(null);
  extractingReader = $state(false);
  extractError = $state<string | null>(null);
  accountDialogOpen = $state(false);
  settingsDialogOpen = $state(false);
  mutedActors = $state<MutedActor[]>([]);
  accounts = $state<AccountSummary[]>([]);
  readerPane = $state<HTMLElement | undefined>();
  scrollProgress = $state(0);
  readerRevealed = $state(false);
  coverSrc = $state<string | null>(null);
  shortcutsOpen = $state(false);
  readerFindQuery = $state("");
  readerFindCount = $state(0);
  readerFindIndex = $state(0);
  hiddenLabels = $state<string[]>([]);
  labelRulesStatus = $state<string | null>(null);
  searchNotice = $state<string | null>(null);

  menuUnlisteners: UnlistenFn[] = [];
  autoExtractAttempted = new Set<string>();
  scrollTimer: ReturnType<typeof setTimeout> | null = null;
  cachedImageUrl = createCachedImageLoader();
  readerRenderer = createReaderRenderer();

  visibleDocuments = $derived(
    this.hiddenLabels.length === 0
      ? this.documents
      : this.documents.filter((d) => !this.isHiddenByLabels(d))
  );
  activeAccount = $derived(
    this.accounts.find((a) => a.is_active) ?? this.accounts[0] ?? null
  );
  selectedDoc = $derived(
    this.documents.find((d) => d.uri === this.selectedUri) ?? null
  );
  selectedLabels = $derived(parseLabels(this.selectedDoc?.labels_json));
  selectedSensitive = $derived(hasSensitiveLabel(this.selectedDoc));
  selectedHiddenByLabel = $derived(
    this.selectedSensitive && !this.readerRevealed && themeStore.labelMode !== "show"
  );
  readerToc = $derived(this.readerRenderer.tocFor(this.selectedDoc?.uri));

  renderBody = (doc: DocumentRecord) => this.readerRenderer.renderBody(doc);

  isHiddenByLabels = (doc: DocumentRecord): boolean => {
    if (this.hiddenLabels.length === 0) return false;
    return parseLabels(doc.labels_json).some((label) =>
      this.hiddenLabels.includes(label.toLowerCase())
    );
  };

  runApplyReaderFind = () => {
    const result = applyReaderFind(this.readerPane, this.readerFindQuery);
    this.readerFindCount = result.count;
    this.readerFindIndex = result.index;
  };

  stepReaderFind = (delta: number) => {
    this.readerFindIndex = moveReaderFind(
      this.readerPane,
      this.readerFindCount,
      this.readerFindIndex,
      delta
    );
  };

  syncReaderImagesAndFind = async () => {
    await tick();
    await hydrateReaderImages(this.readerPane, this.cachedImageUrl);
    this.runApplyReaderFind();
  };

  handleKeydown = (event: KeyboardEvent) => {
    const target = event.target as HTMLElement | null;
    const editable = Boolean(
      target &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.isContentEditable)
    );
    if (event.key === "Escape" && this.selectedUri) {
      event.preventDefault();
      this.backToList();
      return;
    }
    if (editable || event.metaKey || event.ctrlKey || event.altKey) return;
    switch (event.key) {
      case "/":
        event.preventDefault();
        document.querySelector<HTMLInputElement>('input[type="search"]')?.focus();
        break;
      case "r":
        void this.handleRandom();
        break;
      case "g":
        this.activeTab = "discover";
        void this.refreshList();
        break;
      case "f":
        this.activeTab = "following";
        void this.refreshList();
        break;
      case "u":
        this.activeTab = "unread";
        void this.refreshList();
        break;
      case "b":
        this.activeTab = "bookmarked";
        void this.refreshList();
        break;
      case "?":
        event.preventDefault();
        this.shortcutsOpen = true;
        break;
    }
  };

  buildFilter = (): DocumentFilter => {
    const filter: DocumentFilter = {};
    if (this.activeTab === "following") filter.scope = "following";
    if (this.activeTab === "discover") filter.scope = "discover";
    if (this.activeTab === "unread") filter.only_unread = true;
    if (this.activeTab === "bookmarked") filter.only_bookmarked = true;
    if (this.langFilter !== "all") filter.lang = this.langFilter;
    return filter;
  };

  private keepSelectedBody(next: DocumentRecord[]): DocumentRecord[] {
    const currentDoc = this.selectedDoc;
    if (!currentDoc) return next;
    const idx = next.findIndex((d) => d.uri === currentDoc.uri);
    if (idx < 0) return next;
    const incoming = next[idx];
    const hasBody = (d: DocumentRecord) => d.text_content != null || d.extracted_html != null;
    if (!hasBody(incoming) && hasBody(currentDoc)) {
      next[idx] = currentDoc;
    }
    return next;
  }

  refreshList = async () => {
    this.loading = true;
    this.errorMessage = null;
    this.searchNotice = null;
    try {
      const filter = this.buildFilter();
      const q = this.searchQuery.trim();
      this.hasMore = false;
      if (q && this.activeTab === "discover") {
        try {
          this.documents = this.keepSelectedBody(await discoverSearch(q, filter, 50));
        } catch {
          this.documents = this.keepSelectedBody(await searchDocuments(q, filter));
          this.searchNotice = i18n.t("list.localFallback");
        }
      } else if (q) {
        this.documents = this.keepSelectedBody(await searchDocuments(q, filter));
      } else {
        const page = await listDocuments({ ...filter, limit: LIST_PAGE_SIZE, offset: 0 });
        this.documents = this.keepSelectedBody(page);
        this.hasMore = page.length === LIST_PAGE_SIZE;
      }
    } catch (err) {
      this.errorMessage = String(err);
    } finally {
      this.loading = false;
    }
  };

  loadMore = async () => {
    if (this.loadingMore || !this.hasMore) return;
    this.loadingMore = true;
    try {
      const filter = this.buildFilter();
      const page = await listDocuments({
        ...filter,
        limit: LIST_PAGE_SIZE,
        offset: this.documents.length
      });
      if (page.length > 0) {
        const seen = new Set(this.documents.map((d) => d.uri));
        this.documents = [...this.documents, ...page.filter((d) => !seen.has(d.uri))];
      }
      this.hasMore = page.length === LIST_PAGE_SIZE;
    } catch (err) {
      this.errorMessage = String(err);
    } finally {
      this.loadingMore = false;
    }
  };

  openDoc = async (doc: DocumentRecord) => {
    this.selectedUri = doc.uri;
    this.readerRevealed = false;
    this.scrollProgress = doc.scroll_position;
    try {
      const full = await getDocument(doc.uri);
      const idx = this.documents.findIndex((d) => d.uri === full.uri);
      if (idx >= 0) this.documents[idx] = full;
      this.scrollProgress = full.scroll_position;
    } catch (err) {
      this.errorMessage = String(err);
    }
    await tick();
    if (this.readerPane) {
      const maxScroll = this.readerPane.scrollHeight - this.readerPane.clientHeight;
      this.readerPane.scrollTop = maxScroll > 0 ? this.scrollProgress * maxScroll : 0;
    }
  };

  backToList = () => {
    clearReaderFind(this.readerPane);
    this.readerFindQuery = "";
    this.readerFindCount = 0;
    this.selectedUri = null;
    this.scrollProgress = 0;
  };

  handleTagClick = (tag: string) => {
    this.searchQuery = tag;
    this.activeTab = "discover";
    this.backToList();
    void this.refreshList();
  };

  openSettingsDialog = () => {
    this.settingsDialogOpen = true;
    void this.loadMutedActors();
    void this.loadHiddenLabels();
  };

  handleRandom = async () => {
    try {
      const doc = await randomDocument();
      if (!this.documents.some((d) => d.uri === doc.uri)) {
        this.activeTab = "discover";
        this.searchQuery = "";
        await this.refreshList();
      }
      await this.openDoc(doc);
    } catch (err) {
      this.errorMessage = String(err);
    }
  };

  toggleRead = async () => {
    if (!this.selectedDoc) return;
    const next = !this.selectedDoc.is_read;
    try {
      await setRead(this.selectedDoc.uri, next);
      this.selectedDoc.is_read = next;
    } catch (err) {
      this.errorMessage = String(err);
    }
  };

  handleBookmarkClick = async () => {
    if (!this.selectedDoc) return;
    if (this.selectedDoc.is_bookmarked) {
      this.confirmRemoveBookmarkOpen = true;
      return;
    }
    try {
      const ts = await setBookmark(this.selectedDoc.uri, true);
      this.selectedDoc.is_bookmarked = true;
      this.selectedDoc.bookmarked_at = ts;
    } catch (err) {
      this.errorMessage = String(err);
    }
  };

  confirmRemoveBookmark = async () => {
    if (!this.selectedDoc) return;
    try {
      await setBookmark(this.selectedDoc.uri, false);
      this.selectedDoc.is_bookmarked = false;
      this.selectedDoc.bookmarked_at = null;
      this.confirmRemoveBookmarkOpen = false;
      if (this.activeTab === "bookmarked") {
        await this.refreshList();
        if (!this.documents.some((d) => d.uri === this.selectedUri)) {
          this.backToList();
        }
      }
    } catch (err) {
      this.errorMessage = String(err);
    }
  };

  handleFetchDiscover = async () => {
    this.fetchingDiscover = true;
    this.errorMessage = null;
    this.discoverNotice = null;
    try {
      const count = await fetchDiscover(200);
      await this.refreshList();
      this.discoverNotice = i18n.t("status.discoverFetched", { count });
    } catch (err) {
      this.errorMessage = String(err);
    } finally {
      this.fetchingDiscover = false;
    }
  };

  handleFetchReader = async (automatic = false) => {
    if (!this.selectedDoc) return;
    this.extractingReader = true;
    this.errorMessage = null;
    this.extractError = null;
    try {
      const updated = await fetchReader(this.selectedDoc.uri);
      const idx = this.documents.findIndex((d) => d.uri === updated.uri);
      if (idx >= 0) this.documents[idx] = updated;
      if (!updated.extracted_html && !updated.text_content) {
        this.extractError = i18n.t("reader.autoExtractEmpty");
      }
    } catch (err) {
      const message = formatError(err);
      if (automatic) {
        this.extractError = i18n.t("reader.autoExtractFailed", { error: message });
      } else {
        this.errorMessage = message;
      }
    } finally {
      this.extractingReader = false;
    }
  };

  handleScroll = () => {
    if (!this.selectedDoc || !this.readerPane) return;
    const uri = this.selectedDoc.uri;
    const maxScroll = this.readerPane.scrollHeight - this.readerPane.clientHeight;
    const ratio = maxScroll > 0 ? this.readerPane.scrollTop / maxScroll : 0;
    this.scrollProgress = Math.max(0, Math.min(1, ratio));
    if (this.scrollTimer) clearTimeout(this.scrollTimer);
    this.scrollTimer = setTimeout(() => {
      if (!this.selectedDoc) return;
      this.selectedDoc.scroll_position = this.scrollProgress;
      void setScrollPosition(uri, this.scrollProgress);
    }, 200);
  };

  refreshAccounts = async () => {
    try {
      this.accounts = await listAccounts();
    } catch {
      this.accounts = [];
    }
  };

  loadMutedActors = async () => {
    try {
      this.mutedActors = await listMutedActors();
    } catch {
      this.mutedActors = [];
    }
  };

  loadHiddenLabels = async () => {
    try {
      this.hiddenLabels = await getLabelRules();
    } catch {
      this.hiddenLabels = [];
    }
  };

  updateHiddenLabels = async (next: string[]) => {
    const previous = this.hiddenLabels;
    this.hiddenLabels = next;
    try {
      await setLabelRules(next);
      this.labelRulesStatus = null;
    } catch (err) {
      this.hiddenLabels = previous;
      this.labelRulesStatus = formatError(err);
    }
  };

  registerMenuEvents = async () => {
    if (!("__TAURI_INTERNALS__" in window)) return;
    const listeners = await Promise.all([
      listenEvent("menu://refresh", () => void this.refreshList()),
      listenEvent("menu://settings", this.openSettingsDialog),
      listenEvent("menu://shortcuts", () => (this.shortcutsOpen = true)),
      listenEvent("menu://write", () => window.location.assign("/write"))
    ]).catch(() => [] as UnlistenFn[]);
    this.menuUnlisteners = listeners;
  };

  handleUnmute = async (did: string) => {
    try {
      await removeMutedActor(did);
      this.mutedActors = this.mutedActors.filter((a) => a.did !== did);
      await this.refreshList();
    } catch (err) {
      this.errorMessage = formatError(err);
    }
  };

  syncSubscriptionsAndRefresh = async () => {
    try {
      await syncSubscriptions();
      await syncReadingState().catch(() => 0);
      await this.refreshList();
    } catch {
      // No active account or offline: keep the cached feed.
    }
  };

  handleSignedIn = async () => {
    await this.refreshAccounts();
    void this.syncSubscriptionsAndRefresh();
  };

  handleSwitched = async () => {
    await this.refreshAccounts();
    await syncReadingState().catch(() => 0);
    void this.syncSubscriptionsAndRefresh();
    void this.refreshList();
  };

  handleLoggedOut = async () => {
    await this.refreshAccounts();
  };
}
