<script lang="ts">
  import { onMount } from "svelte";
  import { page } from "$app/state";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { Button } from "$lib/components/ui/button";
  import { Badge } from "$lib/components/ui/badge";
  import { Separator } from "$lib/components/ui/separator";
  import { Skeleton } from "$lib/components/ui/skeleton";
  import ArrowLeftIcon from "@lucide/svelte/icons/arrow-left";
  import ExternalLinkIcon from "@lucide/svelte/icons/external-link";
  import RefreshCwIcon from "@lucide/svelte/icons/refresh-cw";
  import {
    formatError,
    listDocuments,
    listPublications,
    syncActor,
    type PublicationRecord
  } from "$lib/api";
  import type { DocumentRecord } from "$lib/types";

  const did = $derived(decodeURIComponent(page.params.did ?? ""));

  let publications = $state<PublicationRecord[]>([]);
  let documents = $state<DocumentRecord[]>([]);
  let loading = $state(true);
  let syncing = $state(false);
  let statusMessage = $state<string | null>(null);

  const handle = $derived(documents.find((d) => d.author_handle)?.author_handle ?? null);

  async function loadAuthor(syncRemote = false) {
    if (!did) return;
    if (syncRemote) syncing = true;
    else loading = true;
    statusMessage = null;
    try {
      if (syncRemote) {
        await syncActor(did);
      }
      const [pubs, docs] = await Promise.all([
        listPublications(did),
        listDocuments({
          scope: "all",
          author_did: did,
          include_future: true,
          limit: 200
        })
      ]);
      publications = pubs;
      documents = docs;
    } catch (err) {
      statusMessage = formatError(err);
    } finally {
      loading = false;
      syncing = false;
    }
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

  onMount(() => {
    void loadAuthor(false);
  });
</script>

<div class="flex h-screen flex-col overflow-hidden bg-background text-foreground">
  <header class="flex h-16 shrink-0 items-center justify-between gap-4 border-b border-border px-6">
    <div class="flex items-center gap-3">
      <Button variant="ghost" size="sm" href="/">
        <ArrowLeftIcon data-icon="inline-start" />
        一覧
      </Button>
      <Separator orientation="vertical" class="h-4" />
      <span class="truncate text-sm font-medium tracking-tight">
        {handle ? `@${handle}` : did}
      </span>
    </div>

    <div class="flex items-center gap-2">
      <Button
        variant="outline"
        size="sm"
        disabled={syncing}
        onclick={() => void loadAuthor(true)}
      >
        <RefreshCwIcon data-icon="inline-start" />
        {syncing ? "同期中..." : "PDS を同期"}
      </Button>
      <Button
        variant="outline"
        size="sm"
        onclick={() => void openUrl(`https://bsky.app/profile/${handle ?? did}`)}
      >
        <ExternalLinkIcon data-icon="inline-start" />
        Bluesky で開く
      </Button>
    </div>
  </header>

  <main class="flex-1 overflow-y-auto">
    <div class="mx-auto flex max-w-4xl flex-col gap-6 px-8 py-10">
      <div class="flex flex-col gap-1">
        <h1 class="text-2xl font-medium tracking-tight">
          {handle ? `@${handle}` : "著者プロフィール"}
        </h1>
        <p class="font-mono text-xs text-muted-foreground">{did}</p>
      </div>

      {#if statusMessage}
        <p class="text-sm text-destructive">{statusMessage}</p>
      {/if}

      {#if publications.length > 0}
        <section class="flex flex-col gap-3">
          <h2 class="text-sm font-medium text-muted-foreground">
            Publications ({publications.length})
          </h2>
          <div class="grid gap-3 sm:grid-cols-2">
            {#each publications as pub (pub.uri)}
              <div class="flex flex-col gap-1.5 rounded-lg border border-border bg-card p-4">
                <div class="flex items-center justify-between gap-2">
                  <span class="truncate text-sm font-medium">{pub.name}</span>
                  {#if pub.show_in_discover}
                    <Badge variant="secondary" class="text-[11px]">Discover</Badge>
                  {/if}
                </div>
                {#if pub.description}
                  <p class="line-clamp-2 text-xs text-muted-foreground">{pub.description}</p>
                {/if}
                <button
                  type="button"
                  class="mt-1 w-fit text-xs text-muted-foreground underline-offset-4 hover:text-foreground hover:underline"
                  onclick={() => void openUrl(pub.url)}
                >
                  {pub.url}
                </button>
              </div>
            {/each}
          </div>
        </section>
      {/if}

      <Separator />

      <section class="flex flex-col gap-3">
        <h2 class="text-sm font-medium text-muted-foreground">
          記事一覧 ({documents.length})
        </h2>
        {#if loading}
          <div class="flex flex-col gap-3">
            <Skeleton class="h-16 w-full" />
            <Skeleton class="h-16 w-full" />
          </div>
        {:else if documents.length === 0}
          <p class="text-sm text-muted-foreground">
            まだ記事が同期されていません。「PDS を同期」を押してください。
          </p>
        {:else}
          <ul class="flex flex-col divide-y divide-border border-t border-b border-border">
            {#each documents as doc (doc.uri)}
              <li class="flex flex-col gap-1 py-4">
                <div class="flex items-baseline justify-between gap-4">
                  <span class="text-base font-medium">{doc.title || "無題の記事"}</span>
                  <span class="shrink-0 text-xs text-muted-foreground tabular-nums">
                    {formatDate(doc.published_at)}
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
                      元サイト
                    </button>
                  {/if}
                </div>
              </li>
            {/each}
          </ul>
        {/if}
      </section>
    </div>
  </main>
</div>
