<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { cn } from "#lib/utils";
  import { i18n } from "#lib/i18n.svelte";
  import { themeStore } from "#lib/theme.svelte";
  import { Badge } from "#lib/components/ui/badge";
  import { Button } from "#lib/components/ui/button";
  import { Input } from "#lib/components/ui/input";
  import { Separator } from "#lib/components/ui/separator";
  import * as Empty from "#lib/components/ui/empty";
  import ArrowLeftIcon from "@lucide/svelte/icons/arrow-left";
  import BookmarkIcon from "@lucide/svelte/icons/bookmark";
  import CheckIcon from "@lucide/svelte/icons/check";
  import ExternalLinkIcon from "@lucide/svelte/icons/external-link";
  import BookOpenIcon from "@lucide/svelte/icons/book-open";
  import RefreshCwIcon from "@lucide/svelte/icons/refresh-cw";
  import PrinterIcon from "@lucide/svelte/icons/printer";
  import {
    estimateMinutes,
    formatDate as formatDateWithLocale,
    parseTags
  } from "#lib/reader";
  import type { DocumentRecord } from "#lib/types";
  import type { TocEntry } from "#lib/markdown";

  let {
    doc,
    selectedLabels,
    selectedHiddenByLabel,
    coverSrc,
    readerToc,
    extractError,
    extractingReader,
    readerFindQuery = $bindable(),
    readerFindCount,
    readerFindIndex,
    scrollProgress = $bindable(),
    readerRevealed = $bindable(),
    readerPane = $bindable(),
    renderBody,
    onBack,
    onToggleRead,
    onBookmarkClick,
    onFetchReader,
    onFindInput,
    onFindStep,
    onTagClick,
    onScroll
  }: {
    doc: DocumentRecord;
    selectedLabels: string[];
    selectedHiddenByLabel: boolean;
    coverSrc: string | null;
    readerToc: TocEntry[];
    extractError: string | null;
    extractingReader: boolean;
    readerFindQuery: string;
    readerFindCount: number;
    readerFindIndex: number;
    scrollProgress: number;
    readerRevealed: boolean;
    readerPane: HTMLElement | undefined;
    renderBody: (doc: DocumentRecord) => string;
    onBack: () => void;
    onToggleRead: () => void | Promise<void>;
    onBookmarkClick: () => void | Promise<void>;
    onFetchReader: () => void | Promise<void>;
    onFindInput: () => void;
    onFindStep: (delta: number) => void;
    onTagClick: (tag: string) => void;
    onScroll: () => void;
  } = $props();

  const formatDate = (iso: string) => formatDateWithLocale(iso, i18n.locale);

  let bodyHost: HTMLElement | undefined = $state();
  let activeHeading = $state<{ uri: string; id: string } | null>(null);
  const activeTocId = $derived(
    activeHeading && activeHeading.uri === doc.uri ? activeHeading.id : null
  );

  function handleReaderScroll() {
    const pane = readerPane;
    if (pane && bodyHost) {
      const headings = bodyHost.querySelectorAll<HTMLElement>("h2, h3");
      const atBottom = pane.scrollTop + pane.clientHeight >= pane.scrollHeight - 4;
      const threshold = pane.getBoundingClientRect().top + 96;
      let current: string | null = null;
      if (atBottom) {
        current = headings[headings.length - 1]?.id || null;
      } else {
        for (const heading of headings) {
          if (heading.getBoundingClientRect().top <= threshold) {
            current = heading.id || null;
          } else {
            break;
          }
        }
      }
      activeHeading = current ? { uri: doc.uri, id: current } : null;
    }
    onScroll();
  }

  function scrollToHeading(id: string) {
    const pane = readerPane;
    const heading = bodyHost?.querySelector<HTMLElement>(`#${CSS.escape(id)}`);
    if (!pane || !heading) return;
    const offset = heading.getBoundingClientRect().top - pane.getBoundingClientRect().top;
    pane.scrollTo({ top: pane.scrollTop + offset - 24, behavior: "smooth" });
    activeHeading = { uri: doc.uri, id };
  }
</script>

<header class="flex h-14 shrink-0 items-center justify-between gap-4 border-b border-border px-6">
  <div class="flex min-w-0 items-center gap-3">
    <Button variant="ghost" size="sm" onclick={onBack}>
      <ArrowLeftIcon data-icon="inline-start" />
      {i18n.t("action.list")}
    </Button>
    <Separator orientation="vertical" class="h-4" />
    <span class="truncate text-xs text-reader-meta tabular-nums">
      {doc.source_domain ?? i18n.t("common.unknown")}{#if doc.content_length > 0} · {i18n.t("common.minutes", { count: estimateMinutes(doc.content_length) })}{/if}
    </span>
  </div>

  <div class="flex shrink-0 items-center gap-2">
    <div class="flex items-center gap-1">
      <Input
        type="search"
        placeholder={i18n.t("reader.findPlaceholder")}
        class="h-8 w-40 text-xs"
        bind:value={readerFindQuery}
        oninput={onFindInput}
        onkeydown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            onFindStep(e.shiftKey ? -1 : 1);
          } else if (e.key === "Escape") {
            readerFindQuery = "";
            onFindInput();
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
      variant={doc.is_read ? "secondary" : "outline"}
      size="sm"
      onclick={() => void onToggleRead()}
    >
      <CheckIcon data-icon="inline-start" />
      {doc.is_read ? i18n.t("reader.markedRead") : i18n.t("reader.markRead")}
    </Button>

    <Button
      variant={doc.is_bookmarked ? "default" : "outline"}
      size="sm"
      onclick={() => void onBookmarkClick()}
    >
      <BookmarkIcon data-icon="inline-start" />
      {doc.is_bookmarked ? i18n.t("reader.saved") : i18n.t("reader.bookmark")}
    </Button>

    {#if doc.canonical_url}
      <Button
        variant="ghost"
        size="sm"
        class="size-8 p-0"
        disabled={extractingReader}
        aria-label={extractingReader ? i18n.t("reader.extracting") : i18n.t("reader.fetchBody")}
        title={extractingReader ? i18n.t("reader.extracting") : i18n.t("reader.fetchBody")}
        onclick={() => void onFetchReader()}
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
          if (doc.canonical_url) void openUrl(doc.canonical_url);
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
  onscroll={handleReaderScroll}
  class="flex-1 overflow-y-auto"
>
  <div class="mx-auto flex max-w-[86rem] gap-10 px-10 py-14">
    <article class="flex min-w-0 max-w-5xl flex-1 flex-col gap-6">
      <div class="flex flex-col gap-3">
        <div class="flex flex-wrap items-center gap-2 text-xs text-reader-meta tabular-nums">
          <span>{formatDate(doc.published_at)}</span>
          {#if doc.author_handle}
            <span>·</span>
            <a
              href="/author/{encodeURIComponent(doc.author_did)}"
              class="font-medium text-foreground/80 underline-offset-4 hover:underline"
            >
              @{doc.author_handle}
            </a>
          {:else if doc.author_did}
            <span>·</span>
            <a
              href="/author/{encodeURIComponent(doc.author_did)}"
              class="text-muted-foreground underline-offset-4 hover:text-foreground hover:underline"
            >
              {i18n.t("reader.authorProfile")}
            </a>
          {/if}
          {#if doc.lang}
            <span aria-hidden="true">·</span>
            <span class="font-mono text-[11px] uppercase tracking-wide text-reader-meta"
              >{doc.lang}</span
            >
          {/if}
          {#each selectedLabels as label (label)}
            <Badge variant="outline" class="rounded-md px-1.5 py-0 text-[11px]">{label}</Badge>
          {/each}
          {#if doc.bookmarked_at}
            <span class="inline-flex items-center gap-1">
              <BookmarkIcon class="size-3 fill-current text-primary" />
              {i18n.t("common.savedOn", { date: formatDate(doc.bookmarked_at) })}
            </span>
          {/if}
        </div>

        <h1 class="text-balance text-5xl font-bold leading-tight tracking-[-0.02em]">
          {doc.title}
        </h1>

        {#if doc.description}
          <p class="text-[15px] leading-relaxed text-muted-foreground">
            {doc.description}
          </p>
        {/if}
      </div>

      {#if coverSrc || doc.cover_image_url}
        <img
          src={coverSrc ?? doc.cover_image_url}
          alt={doc.title}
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
          {#if doc.extracted_html || doc.text_content}
            <div class="prose-yomi" bind:this={bodyHost}>
              {@html renderBody(doc)}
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
                {#if doc.canonical_url}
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
                        onclick={() => void onFetchReader()}
                      >
                        <RefreshCwIcon data-icon="inline-start" />
                        {extractingReader ? i18n.t("reader.fetching") : i18n.t("reader.fetchBody")}
                      </Button>
                      <Button
                        variant="outline"
                        size="sm"
                        onclick={() => {
                          if (doc.canonical_url) void openUrl(doc.canonical_url);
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

      {#if parseTags(doc.tags_json).length > 0}
        <Separator />
        <div class="flex flex-wrap gap-2">
          {#each parseTags(doc.tags_json) as tag (tag)}
            <button
              type="button"
              class="transition-opacity hover:opacity-75"
              onclick={() => onTagClick(tag)}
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
              onclick={(event) => {
                event.preventDefault();
                scrollToHeading(entry.id);
              }}
              aria-current={activeTocId === entry.id ? "location" : undefined}
              class={cn(
                "truncate underline-offset-4 transition-colors hover:text-foreground hover:underline",
                entry.level === 3 && "pl-3",
                activeTocId === entry.id ? "font-medium text-foreground" : "text-muted-foreground"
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
