<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { Button } from "#lib/components/ui/button";
  import { Skeleton } from "#lib/components/ui/skeleton";
  import * as Select from "#lib/components/ui/select";
  import { i18n } from "#lib/i18n.svelte";
  import { formatAuthorDate } from "#lib/author-utils";
  import type { DocumentRecord } from "#lib/types";

  const PAGE_SIZE = 20;

  let { documents, loading }: { documents: DocumentRecord[]; loading: boolean } = $props();

  let sourceFilter = $state("all");
  let monthFilter = $state("all");
  let currentPage = $state(1);
  let previousDocuments: DocumentRecord[] | undefined;

  $effect(() => {
    if (previousDocuments !== undefined && documents !== previousDocuments) {
      currentPage = 1;
    }
    previousDocuments = documents;
  });

  const sourceOptions = $derived(
    [...new Set(documents.map((d) => d.source_domain).filter((d): d is string => !!d))].sort()
  );
  const monthOptions = $derived(
    [...new Set(documents.map((d) => d.published_at.slice(0, 7)).filter(Boolean))].sort().reverse()
  );
  const filteredDocuments = $derived(
    documents.filter(
      (d) =>
        (sourceFilter === "all" || d.source_domain === sourceFilter) &&
        (monthFilter === "all" || d.published_at.startsWith(monthFilter))
    )
  );
  const totalPages = $derived(Math.max(1, Math.ceil(filteredDocuments.length / PAGE_SIZE)));
  const pagedDocuments = $derived(
    filteredDocuments.slice((currentPage - 1) * PAGE_SIZE, currentPage * PAGE_SIZE)
  );
</script>

<section class="flex flex-col gap-3">
  <div class="flex flex-wrap items-center justify-between gap-2">
    <h2 class="text-sm font-medium text-muted-foreground">
      {i18n.t("author.articles")} ({filteredDocuments.length}
      {#if filteredDocuments.length !== documents.length}/{documents.length}{/if})
    </h2>
    {#if documents.length > 0}
      <div class="flex flex-wrap items-center gap-2">
        <Select.Root
          type="single"
          value={sourceFilter}
          onValueChange={(value) => {
            if (value) sourceFilter = value;
            currentPage = 1;
          }}
        >
          <Select.Trigger size="sm" class="w-44 text-xs" aria-label={i18n.t("author.sourceAria")}>
            {sourceFilter === "all" ? i18n.t("author.allSources") : sourceFilter}
          </Select.Trigger>
          <Select.Content>
            <Select.Group>
              <Select.Item value="all" label={i18n.t("author.allSources")}>{i18n.t("author.allSources")}</Select.Item>
              {#each sourceOptions as domain (domain)}
                <Select.Item value={domain} label={domain}>{domain}</Select.Item>
              {/each}
            </Select.Group>
          </Select.Content>
        </Select.Root>
        <Select.Root
          type="single"
          value={monthFilter}
          onValueChange={(value) => {
            if (value) monthFilter = value;
            currentPage = 1;
          }}
        >
          <Select.Trigger size="sm" class="w-36 text-xs" aria-label={i18n.t("author.monthAria")}>
            {monthFilter === "all" ? i18n.t("author.allMonths") : monthFilter}
          </Select.Trigger>
          <Select.Content>
            <Select.Group>
              <Select.Item value="all" label={i18n.t("author.allMonths")}>{i18n.t("author.allMonths")}</Select.Item>
              {#each monthOptions as month (month)}
                <Select.Item value={month} label={month}>{month}</Select.Item>
              {/each}
            </Select.Group>
          </Select.Content>
        </Select.Root>
      </div>
    {/if}
  </div>
  {#if loading}
    <div class="flex flex-col gap-3">
      <Skeleton class="h-16 w-full" />
      <Skeleton class="h-16 w-full" />
    </div>
  {:else if documents.length === 0}
    <p class="text-sm text-muted-foreground">
      {i18n.t("author.noArticlesSynced")}
    </p>
  {:else if filteredDocuments.length === 0}
    <p class="text-sm text-muted-foreground">{i18n.t("author.noArticlesFiltered")}</p>
  {:else}
    <ul class="flex flex-col divide-y divide-border border-t border-b border-border">
      {#each pagedDocuments as doc (doc.uri)}
        <li class="flex flex-col gap-1 py-4">
          <div class="flex items-baseline justify-between gap-4">
            <a
              href="/?open={encodeURIComponent(doc.uri)}"
              class="text-base font-medium underline-offset-4 hover:underline"
            >
              {doc.title || i18n.t("write.untitledArticle")}
            </a>
            <span class="shrink-0 text-xs text-muted-foreground tabular-nums">
              {formatAuthorDate(doc.published_at)}
            </span>
          </div>
          {#if doc.description}
            <p class="line-clamp-2 text-sm text-muted-foreground">{doc.description}</p>
          {/if}
          <div class="flex items-center gap-2 text-xs text-muted-foreground">
            {#if doc.source_domain}
              <span>{doc.source_domain}</span>
            {/if}
            {#if doc.canonical_url}
              <button
                type="button"
                class="underline-offset-4 hover:text-foreground hover:underline"
                onclick={() => {
                  if (doc.canonical_url) void openUrl(doc.canonical_url);
                }}
              >
                {i18n.t("author.openOriginal")}
              </button>
            {/if}
          </div>
        </li>
      {/each}
    </ul>
    {#if totalPages > 1}
      <div class="flex items-center justify-between pt-2">
        <Button
          variant="outline"
          size="sm"
          disabled={currentPage <= 1}
          onclick={() => (currentPage = Math.max(1, currentPage - 1))}
        >
          {i18n.t("author.prev")}
        </Button>
        <span class="text-xs text-muted-foreground tabular-nums">
          {currentPage} / {totalPages}
        </span>
        <Button
          variant="outline"
          size="sm"
          disabled={currentPage >= totalPages}
          onclick={() => (currentPage = Math.min(totalPages, currentPage + 1))}
        >
          {i18n.t("author.next")}
        </Button>
      </div>
    {/if}
  {/if}
</section>
