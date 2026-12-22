<script lang="ts">
  import { onMount, tick } from "svelte";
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
  import {
    fetchReader,
    listDocuments,
    randomDocument,
    searchDocuments,
    setBookmark,
    setRead,
    setScrollPosition,
    syncActor
  } from "$lib/api";
  import type { DocumentFilter, DocumentRecord } from "$lib/types";

  let documents = $state<DocumentRecord[]>([]);
  let selectedUri = $state<string | null>(null);
  let activeTab = $state<"all" | "unread" | "bookmarked">("all");
  let searchQuery = $state("");
  let loading = $state(false);
  let errorMessage = $state<string | null>(null);
  let confirmRemoveBookmarkOpen = $state(false);
  let syncDialogOpen = $state(false);
  let syncHandle = $state("");
  let syncing = $state(false);
  let syncStatus = $state<string | null>(null);
  let extractingReader = $state(false);
  let readerPane: HTMLElement | undefined = $state();
  let scrollProgress = $state(0);
  let scrollTimer: ReturnType<typeof setTimeout> | null = null;

  const selectedDoc = $derived(
    documents.find((d) => d.uri === selectedUri) ?? null
  );

  function buildFilter(): DocumentFilter {
    if (activeTab === "unread") return { only_unread: true };
    if (activeTab === "bookmarked") return { only_bookmarked: true };
    return {};
  }

  async function refreshList() {
    loading = true;
    errorMessage = null;
    try {
      const filter = buildFilter();
      const q = searchQuery.trim();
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
    await tick();
    if (readerPane) {
      const maxScroll = readerPane.scrollHeight - readerPane.clientHeight;
      readerPane.scrollTop = maxScroll > 0 ? doc.scroll_position * maxScroll : 0;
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
        activeTab = "all";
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

  async function handleSync() {
    const target = syncHandle.trim();
    if (!target) return;
    syncing = true;
    syncStatus = null;
    try {
      const count = await syncActor(target);
      syncStatus = `${count} 件の記事を同期しました`;
      await refreshList();
    } catch (err) {
      syncStatus = `同期に失敗しました: ${String(err)}`;
    } finally {
      syncing = false;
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

  onMount(() => {
    void refreshList();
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
            href={selectedDoc.canonical_url}
            target="_blank"
            rel="noreferrer"
          >
            <ExternalLinkIcon data-icon="inline-start" />
            元サイトで見る
          </Button>
        {/if}
      </div>
    </header>

    <div class="h-0.5 w-full bg-border/40" aria-hidden="true">
      <div
        class="h-full bg-primary transition-[width] duration-150"
        style="width: {Math.round(scrollProgress * 100)}%"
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

        <Separator />

        <div class="prose-yomi">
          {@html renderBody(selectedDoc)}
        </div>

        {#if parseTags(selectedDoc.tags_json).length > 0}
          <Separator />
          <div class="flex flex-wrap gap-2">
            {#each parseTags(selectedDoc.tags_json) as tag (tag)}
              <Badge variant="outline">#{tag}</Badge>
            {/each}
          </div>
        {/if}
      </article>
    </main>
  {:else}
    <!-- Library / List Mode (wide, scannable, centered) -->
    <header class="flex h-16 shrink-0 items-center justify-between gap-4 border-b border-border px-6">
      <div class="flex items-center gap-2.5">
        <img src="/yomi_logo.svg" alt="Yomi" class="h-9 w-auto" />
        <span class="text-base font-medium tracking-tight">Yomi</span>
      </div>

      <Tabs.Root
        bind:value={activeTab}
        onValueChange={() => {
          void refreshList();
        }}
      >
        <Tabs.List>
          <Tabs.Trigger value="all">すべて</Tabs.Trigger>
          <Tabs.Trigger value="unread">未読</Tabs.Trigger>
          <Tabs.Trigger value="bookmarked">ブックマーク</Tabs.Trigger>
        </Tabs.List>
      </Tabs.Root>

      <div class="flex items-center gap-2">
        <Button variant="outline" size="sm" onclick={() => (syncDialogOpen = true)}>
          <RefreshCwIcon data-icon="inline-start" />
          PDS同期
        </Button>
        <Button variant="outline" size="sm" onclick={handleRandom}>
          <ShuffleIcon data-icon="inline-start" />
          ランダムに1本
        </Button>
      </div>
    </header>

    <main class="flex-1 overflow-y-auto">
      <div class="mx-auto flex max-w-5xl flex-col gap-6 px-8 py-10">
        <div class="flex flex-wrap items-center justify-between gap-4">
          <div class="flex items-baseline gap-2.5">
            <h1 class="text-xl font-medium tracking-tight">
              {activeTab === "all"
                ? "すべての記事"
                : activeTab === "unread"
                  ? "未読"
                  : "ブックマーク"}
            </h1>
            <span class="text-xs text-muted-foreground tabular-nums">
              {documents.length} 件
            </span>
          </div>

          <form
            class="flex w-full max-w-xs items-center gap-2"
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
                    <div class="flex min-w-0 flex-1 items-start gap-2.5">
                      {#if !doc.is_read}
                        <span
                          class="mt-2 size-1.5 shrink-0 rounded-full bg-primary"
                          aria-label="未読"
                        ></span>
                      {/if}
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
                    <p
                      class={cn(
                        "line-clamp-2 text-sm leading-relaxed text-muted-foreground",
                        !doc.is_read && "pl-4"
                      )}
                    >
                      {doc.description}
                    </p>
                  {/if}

                  <div
                    class={cn(
                      "flex flex-wrap items-center gap-2 text-xs text-muted-foreground tabular-nums",
                      !doc.is_read && "pl-4"
                    )}
                  >
                    <span class="font-medium text-foreground/75">
                      {doc.source_domain ?? "unknown"}
                    </span>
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

<Dialog.Root bind:open={syncDialogOpen}>
  <Dialog.Content>
    <Dialog.Header>
      <Dialog.Title>PDS から記事を同期</Dialog.Title>
      <Dialog.Description>
        handle または DID を入力すると、Standard.site の公開レコードを取得してローカル DB に保存します。
      </Dialog.Description>
    </Dialog.Header>

    <form
      class="flex flex-col gap-3"
      onsubmit={(e) => {
        e.preventDefault();
        void handleSync();
      }}
    >
      <Input
        placeholder="例: k.rmc-8.com または did:plc:..."
        autocapitalize="none"
        autocorrect="off"
        autocomplete="off"
        spellcheck={false}
        bind:value={syncHandle}
      />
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
