<script lang="ts">
  import { onMount, tick } from "svelte";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { marked } from "marked";
  import DOMPurify from "dompurify";
  import { cn } from "$lib/utils";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import { Badge } from "$lib/components/ui/badge";
  import { Separator } from "$lib/components/ui/separator";
  import { Skeleton } from "$lib/components/ui/skeleton";
  import * as Alert from "$lib/components/ui/alert";
  import * as AlertDialog from "$lib/components/ui/alert-dialog";
  import * as Dialog from "$lib/components/ui/dialog";
  import * as Empty from "$lib/components/ui/empty";
  import * as Select from "$lib/components/ui/select";
  import * as Tabs from "$lib/components/ui/tabs";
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
  import { i18n, LOCALE_OPTIONS, type Locale } from "$lib/i18n.svelte";
  import { themeStore, type ThemeMode } from "$lib/theme.svelte";
  import {
    discoverSearch,
    fetchDiscover,
    fetchReader,
    formatError,
    getDocument,
    listAccounts,
    listDocuments,
    loginAppPassword,
    loginOAuth,
    logoutAccount,
    randomDocument,
    searchActors,
    searchDocuments,
    setBookmark,
    setRead,
    setScrollPosition,
    switchAccount,
    syncActor
  } from "$lib/api";
  import type {
    AccountSummary,
    ActorSearchResult,
    DocumentFilter,
    DocumentRecord
  } from "$lib/types";

  const SUPPORTED_LANGS = new Set(["ja", "en", "ko", "es", "pt", "fr", "de"]);
  const DISCOVER_CATEGORIES = [
    "日記",
    "テクノロジー",
    "ゲーム",
    "旅行",
    "エンタメ",
    "アート",
    "写真",
    "ライフスタイル",
    "読書",
    "グルメ",
    "音楽",
    "アニメ",
    "漫画",
    "スポーツ",
    "健康",
    "ビジネス",
    "サイエンス",
    "教育",
    "政治"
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
  let accountDialogOpen = $state(false);
  let settingsDialogOpen = $state(false);
  let accounts = $state<AccountSummary[]>([]);
  let loginHandle = $state("");
  let loginPassword = $state("");
  let loggingIn = $state(false);
  let showAppPassword = $state(false);
  let authStatus = $state<string | null>(null);
  let readerPane: HTMLElement | undefined = $state();
  let scrollProgress = $state(0);
  let scrollTimer: ReturnType<typeof setTimeout> | null = null;

  const LANG_OPTIONS = [
    { value: "all", label: "すべての言語" },
    { value: "ja", label: "日本語 (JA)" },
    { value: "en", label: "English (EN)" },
    { value: "ko", label: "한국어 (KO)" },
    { value: "es", label: "Español (ES)" },
    { value: "pt", label: "Português (PT)" },
    { value: "fr", label: "Français (FR)" },
    { value: "de", label: "Deutsch (DE)" }
  ];

  const langLabel = $derived(
    LANG_OPTIONS.find((opt) => opt.value === langFilter)?.label ?? "すべての言語"
  );

  const activeAccount = $derived(
    accounts.find((a) => a.is_active) ?? accounts[0] ?? null
  );

  const selectedDoc = $derived(
    documents.find((d) => d.uri === selectedUri) ?? null
  );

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
    try {
      const filter = buildFilter();
      const q = searchQuery.trim();
      if (q && activeTab === "discover") {
        await discoverSearch(q, 30);
      }
      documents = q ? await searchDocuments(q, filter) : await listDocuments(filter);
    } catch (err) {
      errorMessage = String(err);
    } finally {
      loading = false;
    }
  }

  async function openDoc(doc: DocumentRecord) {
    selectedUri = doc.uri;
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
      syncStatus = `${target} から ${count} 件の記事を同期しました`;
      await refreshList();
    } catch (err) {
      syncStatus = `同期に失敗しました: ${String(err)}`;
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
        syncStatus = "該当するアカウントが見つかりませんでした";
      }
    } catch (err) {
      syncStatus = `検索に失敗しました: ${String(err)}`;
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
      discoverNotice = `グローバルから ${count} 件取得しました`;
    } catch (err) {
      errorMessage = String(err);
    } finally {
      fetchingDiscover = false;
    }
  }

  async function handleFetchReader() {
    if (!selectedDoc) return;
    extractingReader = true;
    errorMessage = null;
    try {
      const updated = await fetchReader(selectedDoc.uri);
      const idx = documents.findIndex((d) => d.uri === updated.uri);
      if (idx >= 0) {
        documents[idx] = updated;
      }
    } catch (err) {
      errorMessage = String(err);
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
    return d.toLocaleDateString("ja-JP", {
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

  function estimateMinutes(text: string | null): number {
    if (!text) return 1;
    return Math.max(1, Math.round(text.length / 400));
  }

  const renderedCache = new Map<string, string>();

  function resolveUrl(raw: string, base: string | null): string {
    if (!base || !raw) return raw;
    if (/^(https?:|mailto:|#|data:)/i.test(raw)) return raw;
    try {
      return new URL(raw, base).toString();
    } catch {
      return raw;
    }
  }

  function renderBody(doc: DocumentRecord): string {
    const cacheKey = `${doc.uri}|${doc.synced_at}|${doc.extracted_html ? "html" : "md"}`;
    const cached = renderedCache.get(cacheKey);
    if (cached !== undefined) return cached;

    let rawHtml = "";
    if (doc.extracted_html) {
      rawHtml = doc.extracted_html;
    } else if (doc.text_content) {
      const normalized = doc.text_content.replace(
        /^```([a-zA-Z0-9_-]+):([^\n]+)$/gm,
        (_, lang: string, title: string) =>
          `<div class="code-title">${title.trim()}</div>\n\`\`\`${lang}`
      );
      rawHtml = marked.parse(normalized, { async: false, breaks: true });
    }

    const sanitized = DOMPurify.sanitize(rawHtml, {
      ADD_ATTR: ["target", "rel", "loading"]
    });

    let finalHtml = sanitized;
    if (typeof DOMParser !== "undefined") {
      const parsed = new DOMParser().parseFromString(sanitized, "text/html");
      const base = doc.canonical_url ?? (doc.source_domain ? `https://${doc.source_domain}` : null);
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
      finalHtml = parsed.body.innerHTML;
    }

    renderedCache.set(cacheKey, finalHtml);
    return finalHtml;
  }

  async function refreshAccounts() {
    try {
      accounts = await listAccounts();
    } catch {
      accounts = [];
    }
  }

  async function handleOAuthLogin() {
    loggingIn = true;
    authStatus = "ブラウザでログインを完了してください...";
    try {
      const account = await loginOAuth(loginHandle.trim());
      authStatus = `@${account.handle} でログインしました`;
      await refreshAccounts();
    } catch (err) {
      authStatus = `OAuth ログインに失敗しました: ${formatError(err)}`;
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
      authStatus = `@${account.handle} でログインしました`;
      await refreshAccounts();
    } catch (err) {
      authStatus = `ログインに失敗しました: ${formatError(err)}`;
    } finally {
      loggingIn = false;
    }
  }

  async function handleSwitchAccount(did: string) {
    try {
      await switchAccount(did);
      authStatus = "アカウントを切り替えました";
      await refreshAccounts();
    } catch (err) {
      authStatus = `切り替えに失敗しました: ${formatError(err)}`;
    }
  }

  async function handleLogout(did: string) {
    try {
      await logoutAccount(did);
      authStatus = "ログアウトしました";
      await refreshAccounts();
    } catch (err) {
      authStatus = `ログアウトに失敗しました: ${formatError(err)}`;
    }
  }

  function shortDid(did: string): string {
    return did.length > 28 ? `${did.slice(0, 18)}…${did.slice(-6)}` : did;
  }

  onMount(async () => {
    void refreshList();
    void refreshAccounts();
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

<div class="flex h-screen flex-col overflow-hidden bg-background text-foreground">
  {#if selectedDoc}
    <!-- Reading Mode (centered, quiet) -->
    <header class="flex h-14 shrink-0 items-center justify-between gap-4 border-b border-border px-6">
      <div class="flex min-w-0 items-center gap-3">
        <Button variant="ghost" size="sm" onclick={backToList}>
          <ArrowLeftIcon data-icon="inline-start" />
          一覧
        </Button>
        <Separator orientation="vertical" class="h-4" />
        <span class="truncate text-xs text-muted-foreground tabular-nums">
          {selectedDoc.source_domain ?? "unknown"} · 約 {estimateMinutes(selectedDoc.text_content)} 分
        </span>
      </div>

      <div class="flex shrink-0 items-center gap-2">
        <Button
          variant={selectedDoc.is_read ? "secondary" : "outline"}
          size="sm"
          onclick={toggleRead}
        >
          <CheckIcon data-icon="inline-start" />
          {selectedDoc.is_read ? "既読" : "既読にする"}
        </Button>

        <Button
          variant={selectedDoc.is_bookmarked ? "default" : "outline"}
          size="sm"
          onclick={handleBookmarkClick}
        >
          <BookmarkIcon data-icon="inline-start" />
          {selectedDoc.is_bookmarked ? "保存済み" : "保存"}
        </Button>

        {#if selectedDoc.canonical_url}
          <Button
            variant="outline"
            size="sm"
            disabled={extractingReader}
            onclick={handleFetchReader}
          >
            <RefreshCwIcon data-icon="inline-start" />
            {extractingReader ? "抽出中..." : "本文を取得"}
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
            元サイトで見る
          </Button>
        {/if}
        <Button
          variant="ghost"
          size="sm"
          class="size-8 p-0"
          aria-label="印刷 / PDF"
          title="印刷 / PDF"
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
      <article class="mx-auto flex max-w-5xl flex-col gap-6 px-10 py-14">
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
                著者プロフィール
              </a>
            {/if}
            {#if selectedDoc.lang}
              <Badge variant="secondary" class="px-1.5 py-0 text-[11px] uppercase">
                {selectedDoc.lang}
              </Badge>
            {/if}
            {#if selectedDoc.bookmarked_at}
              <span>· 保存日 {formatDate(selectedDoc.bookmarked_at)}</span>
            {/if}
          </div>

          <h1 class="text-3xl font-medium leading-snug tracking-tight">
            {selectedDoc.title}
          </h1>

          {#if selectedDoc.description}
            <p class="text-[15px] leading-relaxed text-muted-foreground">
              {selectedDoc.description}
            </p>
          {/if}
        </div>

        {#if selectedDoc?.cover_image_url}
          <img
            src={selectedDoc.cover_image_url}
            alt={selectedDoc.title}
            class="aspect-[1.91/1] w-full rounded-lg object-cover"
            loading="lazy"
          />
        {/if}

        <Separator />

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
                <Empty.Title>本文が PDS に含まれていません</Empty.Title>
                <Empty.Description>
                  元サイトから本文を抽出するか、ブラウザで元サイトを開いて読めます。
                </Empty.Description>
              </Empty.Header>
              {#if selectedDoc.canonical_url}
                <Empty.Content>
                  <div class="flex flex-wrap items-center justify-center gap-2">
                    <Button
                      variant="default"
                      size="sm"
                      disabled={extractingReader}
                      onclick={handleFetchReader}
                    >
                      <RefreshCwIcon data-icon="inline-start" />
                      {extractingReader ? "取得中..." : "本文を取得"}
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
                      元サイトで見る
                    </Button>
                  </div>
                </Empty.Content>
              {/if}
            </Empty.Root>
          </div>
        {/if}

        {#if parseTags(selectedDoc.tags_json).length > 0}
          {#if selectedDoc?.cover_image_url}
          <img
            src={selectedDoc.cover_image_url}
            alt={selectedDoc.title}
            class="aspect-[1.91/1] w-full rounded-lg object-cover"
            loading="lazy"
          />
        {/if}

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
                <Badge variant="outline">#{tag}</Badge>
              </button>
            {/each}
          </div>
        {/if}
      </article>
    </main>
  {:else}
    <!-- Library / List Mode (wide, scannable, centered) -->
    <header class="flex h-16 shrink-0 items-center justify-between gap-4 border-b border-border px-6">
      <div class="flex items-center gap-2.5">
        <img src="/favicon.png" alt="Yomi" class="size-8 rounded-md" />
        <span class="text-base font-medium tracking-tight">Yomi</span>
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
          aria-label="設定"
          title="設定"
          onclick={() => (settingsDialogOpen = true)}
        >
          <SettingsIcon class="size-4" />
        </Button>
        <Button variant="outline" size="sm" href="/write">
          <PenLineIcon data-icon="inline-start" />
          {i18n.t("action.write")}
        </Button>
        <Button
          variant={activeAccount ? "secondary" : "default"}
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
            <h1 class="text-xl font-medium tracking-tight">
              {activeTab === "following"
                ? "フォロー"
                : activeTab === "discover"
                  ? "グローバル"
                  : activeTab === "unread"
                    ? "未読"
                    : "ブックマーク"}
            </h1>
            <span class="text-xs text-muted-foreground tabular-nums">
              {documents.length} 件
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
              {fetchingDiscover ? "取得中..." : "新着"}
            </Button>
            <Button variant="ghost" size="sm" onclick={() => (syncDialogOpen = true)}>
              <SearchIcon data-icon="inline-start" />
              著者追加
            </Button>
            <Button variant="ghost" size="sm" onclick={handleRandom}>
              <ShuffleIcon data-icon="inline-start" />
              ランダム
            </Button>
            <Select.Root
              type="single"
              bind:value={langFilter}
              onValueChange={() => void refreshList()}
            >
              <Select.Trigger size="sm" class="w-40" aria-label="言語フィルター">
                {langLabel}
              </Select.Trigger>
              <Select.Content>
                <Select.Group>
                  {#each LANG_OPTIONS as opt (opt.value)}
                    <Select.Item value={opt.value} label={opt.label}>
                      {opt.label}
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
                  strokeWidth={1.5}
                />
                <Input
                  type="search"
                  placeholder="検索"
                  class="pl-8"
                  bind:value={searchQuery}
                />
              </div>
              <Button type="submit" variant="secondary" size="sm">検索</Button>
            </form>
          </div>
        </div>

        {#if activeTab === "discover"}
          <div class="flex flex-nowrap gap-1.5 overflow-x-auto pb-1">
            {#each DISCOVER_CATEGORIES as cat (cat)}
              <Button
                variant={searchQuery === cat ? "default" : "outline"}
                size="sm"
                class="h-7 shrink-0 px-2.5 text-xs"
                onclick={() => {
                  searchQuery = cat;
                  void refreshList();
                }}
              >
                {cat}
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
            <Alert.Title>読み込みエラー</Alert.Title>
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
        {:else if documents.length === 0}
          <div class="py-12">
            <Empty.Root>
              <Empty.Header>
                <Empty.Media variant="icon">
                  <BookOpenIcon />
                </Empty.Media>
                <Empty.Title>記事がありません</Empty.Title>
                <Empty.Description>検索条件やタブを変更してください</Empty.Description>
              </Empty.Header>
            </Empty.Root>
          </div>
        {:else}
          <ul class="flex flex-col divide-y divide-border border-t border-b border-border">
            {#each documents as doc (doc.uri)}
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
                          "line-clamp-2 text-base font-medium leading-snug tracking-tight",
                          doc.is_read && "font-normal text-muted-foreground"
                        )}
                      >
                        {doc.title}
                      </h2>
                    </div>

                    <div class="flex shrink-0 items-center gap-2 pt-0.5 text-xs text-muted-foreground tabular-nums">
                      <span>{formatDate(doc.published_at)}</span>
                      {#if doc.is_bookmarked}
                        <BookmarkIcon
                          class="size-4 fill-current text-primary"
                          strokeWidth={1.5}
                        />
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
                      {doc.source_domain ?? "unknown"}
                    </span>
                    {#if doc.author_handle}
                      <span>·</span>
                      <span>@{doc.author_handle}</span>
                    {/if}
                    <span>·</span>
                    <span>約 {estimateMinutes(doc.text_content)} 分</span>
                    {#if doc.lang}
                      <Badge variant="secondary" class="px-1.5 py-0 text-[11px] uppercase">
                        {doc.lang}
                      </Badge>
                    {/if}
                    {#if activeTab === "bookmarked" && doc.bookmarked_at}
                      <span>· 保存日 {formatDate(doc.bookmarked_at)}</span>
                    {/if}
                  </div>
                </button>
              </li>
            {/each}
          </ul>
        {/if}
      </div>
    </main>
  {/if}
</div>

<AlertDialog.Root bind:open={confirmRemoveBookmarkOpen}>
  <AlertDialog.Content>
    <AlertDialog.Header>
      <AlertDialog.Title>ブックマークを解除しますか？</AlertDialog.Title>
      <AlertDialog.Description>
        「{selectedDoc?.title ?? ""}」を保存済み一覧から外します。
      </AlertDialog.Description>
    </AlertDialog.Header>
    <AlertDialog.Footer>
      <AlertDialog.Cancel>キャンセル</AlertDialog.Cancel>
      <AlertDialog.Action onclick={confirmRemoveBookmark}>解除する</AlertDialog.Action>
    </AlertDialog.Footer>
  </AlertDialog.Content>
</AlertDialog.Root>

<Dialog.Root bind:open={accountDialogOpen}>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>アカウント</Dialog.Title>
      <Dialog.Description>
        AT Protocol アカウントでログインして、複数アカウントを切り替えられます。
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
                  使用中
                </span>
              {:else}
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  onclick={() => void handleSwitchAccount(acc.did)}
                >
                  切替
                </Button>
              {/if}
              <Button
                type="button"
                variant="ghost"
                size="sm"
                onclick={() => void handleLogout(acc.did)}
              >
                削除
              </Button>
            </div>
          {/each}
        </div>
        {#if selectedDoc?.cover_image_url}
          <img
            src={selectedDoc.cover_image_url}
            alt={selectedDoc.title}
            class="aspect-[1.91/1] w-full rounded-lg object-cover"
            loading="lazy"
          />
        {/if}

        <Separator />
      {/if}

      <div class="flex flex-col gap-3">
        <Input
          placeholder="handle (例: example.bsky.social / 空欄可)"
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
          {loggingIn ? "もう一度ブラウザで開く" : "ブラウザでログイン (OAuth)"}
        </Button>

        <div class="flex justify-center">
          <button
            type="button"
            class="text-xs text-muted-foreground underline-offset-4 hover:text-foreground hover:underline"
            onclick={() => (showAppPassword = !showAppPassword)}
          >
            {showAppPassword ? "App Password を閉じる" : "App Password でログインする"}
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
              {loggingIn ? "ログイン中..." : "App Password でログイン"}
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
      <Dialog.Title>著者を探して追加</Dialog.Title>
      <Dialog.Description>
        名前や handle、DID で著者を探し、Standard.site の公開記事を取り込みます。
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
          placeholder="例: example.bsky.social または名前で検索"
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
          {searchingActors ? "検索中" : "探す"}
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
                同期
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
          閉じる
        </Button>
        <Button type="submit" disabled={syncing}>
          <RefreshCwIcon data-icon="inline-start" />
          {syncing ? "同期中..." : "同期する"}
        </Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>

<!-- Settings Dialog -->
<Dialog.Root bind:open={settingsDialogOpen}>
  <Dialog.Content class="sm:max-w-sm">
    <Dialog.Header>
      <Dialog.Title>設定</Dialog.Title>
      <Dialog.Description>外観と表示言語を変更できます。</Dialog.Description>
    </Dialog.Header>

    <div class="flex flex-col gap-5 py-2">
      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-muted-foreground">テーマ</span>
        <Tabs.Root
          value={themeStore.mode}
          onValueChange={(v) => themeStore.set(v as ThemeMode)}
        >
          <Tabs.List class="grid w-full grid-cols-3">
            <Tabs.Trigger value="system">システム</Tabs.Trigger>
            <Tabs.Trigger value="light">ライト</Tabs.Trigger>
            <Tabs.Trigger value="dark">ダーク</Tabs.Trigger>
          </Tabs.List>
        </Tabs.Root>
      </div>

      <div class="flex flex-col gap-2">
        <div class="flex items-center justify-between">
          <span class="text-xs font-medium text-muted-foreground">文字サイズ</span>
          <span class="text-xs text-muted-foreground tabular-nums">{themeStore.fontSize}px</span>
        </div>
        <input
          type="range"
          min="14"
          max="24"
          step="1"
          value={themeStore.fontSize}
          aria-label="文字サイズ"
          class="h-2 w-full cursor-pointer accent-primary"
          oninput={(e) => themeStore.setFontSize(Number(e.currentTarget.value))}
        />
      </div>

      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-muted-foreground">表示言語</span>
        <Select.Root
          type="single"
          value={i18n.locale}
          onValueChange={(v) => i18n.set(v as Locale)}
        >
          <Select.Trigger class="w-full" aria-label="表示言語">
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
    </div>

    <Dialog.Footer>
      <Button type="button" variant="outline" onclick={() => (settingsDialogOpen = false)}>
        閉じる
      </Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
