<script lang="ts">
  import { cn } from "#lib/utils";
  import { i18n } from "#lib/i18n.svelte";
  import { Button } from "#lib/components/ui/button";
  import { Input } from "#lib/components/ui/input";
  import { Skeleton } from "#lib/components/ui/skeleton";
  import * as Alert from "#lib/components/ui/alert";
  import * as Empty from "#lib/components/ui/empty";
  import * as Select from "#lib/components/ui/select";
  import * as Tabs from "#lib/components/ui/tabs";
  import SearchIcon from "@lucide/svelte/icons/search";
  import BookmarkIcon from "@lucide/svelte/icons/bookmark";
  import ShuffleIcon from "@lucide/svelte/icons/shuffle";
  import BookOpenIcon from "@lucide/svelte/icons/book-open";
  import CircleAlertIcon from "@lucide/svelte/icons/circle-alert";
  import CompassIcon from "@lucide/svelte/icons/compass";
  import PenLineIcon from "@lucide/svelte/icons/pen-line";
  import SettingsIcon from "@lucide/svelte/icons/settings";
  import { estimateMinutes, formatDate as formatDateWithLocale } from "#lib/reader";
  import type { AccountSummary, DocumentRecord } from "#lib/types";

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

  let {
    activeTab = $bindable(),
    langFilter = $bindable(),
    searchQuery = $bindable(),
    visibleDocuments,
    documentsCount,
    loading,
    loadingMore,
    hasMore,
    errorMessage,
    discoverNotice,
    searchNotice,
    fetchingDiscover,
    activeAccount,
    onRefresh,
    onFetchDiscover,
    onRandom,
    onOpenDoc,
    onLoadMore,
    onOpenSettings,
    onOpenSync,
    onOpenAccount
  }: {
    activeTab: "following" | "discover" | "unread" | "bookmarked";
    langFilter: string;
    searchQuery: string;
    visibleDocuments: DocumentRecord[];
    documentsCount: number;
    loading: boolean;
    loadingMore: boolean;
    hasMore: boolean;
    errorMessage: string | null;
    discoverNotice: string | null;
    searchNotice: string | null;
    fetchingDiscover: boolean;
    activeAccount: AccountSummary | null;
    onRefresh: () => void | Promise<void>;
    onFetchDiscover: () => void | Promise<void>;
    onRandom: () => void | Promise<void>;
      onOpenDoc: (doc: DocumentRecord) => void | Promise<void>;
      onLoadMore: () => void | Promise<void>;
      onOpenSettings: () => void;
      onOpenSync: () => void;
      onOpenAccount: () => void;
  } = $props();

  const formatDate = (iso: string) => formatDateWithLocale(iso, i18n.locale);
  const langLabel = $derived(
    LANG_OPTIONS.find((opt) => opt.value === langFilter)?.label || i18n.t("lang.all")
  );
</script>

<header class="flex h-16 shrink-0 items-center justify-between gap-4 border-b border-border px-6">
  <div class="flex items-center gap-2.5">
    <img src="/favicon.png" alt="Yomi" class="size-8 rounded-md dark:invert" />
    <span class="text-base font-medium">Yomi</span>
  </div>

  <Tabs.Root
    bind:value={activeTab}
    onValueChange={() => {
      void onRefresh();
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
      onclick={onOpenSettings}
    >
      <SettingsIcon class="size-4" />
    </Button>
    <Button variant="default" size="sm" href="/write">
      <PenLineIcon data-icon="inline-start" />
      {i18n.t("action.write")}
    </Button>
    <Button variant="secondary" size="sm" onclick={onOpenAccount}>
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
          onclick={() => void onFetchDiscover()}
        >
          <CompassIcon data-icon="inline-start" />
          {fetchingDiscover ? i18n.t("reader.fetching") : i18n.t("action.refresh")}
        </Button>
        <Button variant="ghost" size="sm" onclick={onOpenSync}>
          <SearchIcon data-icon="inline-start" />
          {i18n.t("action.addAuthor")}
        </Button>
        <Button variant="ghost" size="sm" onclick={() => void onRandom()}>
          <ShuffleIcon data-icon="inline-start" />
          {i18n.t("action.random")}
        </Button>
        <Select.Root
          type="single"
          bind:value={langFilter}
          onValueChange={() => void onRefresh()}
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
            void onRefresh();
          }}
        >
          <div class="flex-1">
            <Input
              type="search"
              placeholder={i18n.t("list.searchPlaceholder")}
              bind:value={searchQuery}
            />
          </div>
          <Button
            type="submit"
            variant="secondary"
            size="sm"
            class="size-8 shrink-0 px-0"
            aria-label={i18n.t("action.search")}
            title={i18n.t("action.search")}
          >
            <SearchIcon class="size-4" />
          </Button>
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
              void onRefresh();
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
    {:else if loading && documentsCount === 0}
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
              onclick={() => void onOpenDoc(doc)}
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
                  <span aria-hidden="true">·</span>
                  <span class="font-mono text-[11px] uppercase tracking-wide text-muted-foreground/80"
                    >{doc.lang}</span
                  >
                {/if}
                {#if activeTab === "bookmarked" && doc.bookmarked_at}
                  <span aria-hidden="true">·</span>
                  <span>{i18n.t("common.savedOn", { date: formatDate(doc.bookmarked_at) })}</span>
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
            onclick={() => void onLoadMore()}
          >
            {loadingMore ? i18n.t("list.loadingMore") : i18n.t("list.loadMore")}
          </Button>
        </div>
      {/if}
    {/if}
  </div>
</main>
