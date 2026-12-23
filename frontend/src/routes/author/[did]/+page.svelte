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
    getActorProfile,
    listAccounts,
    listDocuments,
    listPublications,
    listSubscriptions,
    subscribePublication,
    syncActor,
    type ActorProfile,
    type PublicationRecord,
    type SubscriptionRecord
  } from "$lib/api";
  import type { DocumentRecord } from "$lib/types";

  const PAGE_SIZE = 20;
  const did = $derived(decodeURIComponent(page.params.did ?? ""));

  let publications = $state<PublicationRecord[]>([]);
  let documents = $state<DocumentRecord[]>([]);
  let subscriptions = $state<SubscriptionRecord[]>([]);
  let profile = $state<ActorProfile | null>(null);
  let activeAccountDid = $state<string | null>(null);
  let subscribedUris = $state<string[]>([]);
  let subscribingUri = $state<string | null>(null);
  let currentPage = $state(1);
  let loading = $state(true);
  let syncing = $state(false);
  let statusMessage = $state<string | null>(null);

  const isSelf = $derived(activeAccountDid !== null && activeAccountDid === did);

  const handle = $derived(documents.find((d) => d.author_handle)?.author_handle ?? null);
  const totalPages = $derived(Math.max(1, Math.ceil(documents.length / PAGE_SIZE)));
  const pagedDocuments = $derived(
    documents.slice((currentPage - 1) * PAGE_SIZE, currentPage * PAGE_SIZE)
  );

  async function handleSubscribe(pubUri: string) {
    subscribingUri = pubUri;
    statusMessage = null;
    try {
      await subscribePublication(pubUri);
      if (!subscribedUris.includes(pubUri)) {
        subscribedUris = [...subscribedUris, pubUri];
      }
    } catch (err) {
      statusMessage = `購読に失敗しました: ${formatError(err)}`;
    } finally {
      subscribingUri = null;
    }
  }

  async function loadAuthor(syncRemote = false) {
    if (!did) return;
    if (syncRemote) syncing = true;
    else loading = true;
    statusMessage = null;
    try {
      if (syncRemote) {
        await syncActor(did);
      }
      const [pubs, docs, subs, prof] = await Promise.all([
        listPublications(did),
        listDocuments({
          scope: "all",
          author_did: did,
          include_future: true,
          limit: 200
        }),
        listSubscriptions(did).catch(() => [] as SubscriptionRecord[]),
        getActorProfile(did).catch(() => null)
      ]);
      publications = pubs;
      documents = docs;
      subscriptions = subs;
      profile = prof;
      currentPage = 1;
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

  onMount(async () => {
    try {
      const accounts = await listAccounts();
      activeAccountDid = (accounts.find((a) => a.is_active) ?? accounts[0])?.did ?? null;
    } catch {
      activeAccountDid = null;
    }
    await loadAuthor(false);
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
      <div class="flex items-start gap-4">
        {#if profile?.avatar}
          <img
            src={profile.avatar}
            alt={profile.displayName ?? profile.handle}
            class="size-16 shrink-0 rounded-full border border-border object-cover"
            loading="lazy"
          />
        {/if}
        <div class="flex min-w-0 flex-col gap-1">
          <h1 class="text-2xl font-medium tracking-tight">
            {profile?.displayName || (profile?.handle ? `@${profile.handle}` : handle ? `@${handle}` : "著者プロフィール")}
          </h1>
          <p class="text-sm text-muted-foreground">
            @{profile?.handle ?? handle ?? did}
          </p>
          {#if profile?.description}
            <p class="mt-2 whitespace-pre-line text-sm leading-relaxed text-foreground/90">
              {profile.description}
            </p>
          {/if}
          <p class="mt-1 font-mono text-xs text-muted-foreground">{did}</p>
        </div>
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
                <div class="mt-1 flex items-center justify-between gap-2">
                  <button
                    type="button"
                    class="truncate text-xs text-muted-foreground underline-offset-4 hover:text-foreground hover:underline"
                    onclick={() => void openUrl(pub.url)}
                  >
                    {pub.url}
                  </button>
                  {#if !isSelf}
                    <Button
                      variant={subscribedUris.includes(pub.uri) ? "secondary" : "default"}
                      size="sm"
                      class="h-7 shrink-0 px-2.5 text-xs"
                      disabled={subscribingUri === pub.uri || subscribedUris.includes(pub.uri)}
                      onclick={() => void handleSubscribe(pub.uri)}
                    >
                      {subscribedUris.includes(pub.uri)
                        ? "購読済み"
                        : subscribingUri === pub.uri
                          ? "処理中..."
                          : "購読"}
                    </Button>
                  {/if}
                </div>
              </div>
            {/each}
          </div>
        </section>
      {/if}

      {#if subscriptions.length > 0}
        <section class="flex flex-col gap-3">
          <h2 class="text-sm font-medium text-muted-foreground">
            購読中 ({subscriptions.length})
          </h2>
          <div class="flex flex-wrap gap-2">
            {#each subscriptions as sub (sub.uri)}
              <a
                href="/author/{encodeURIComponent(sub.publication_did)}"
                class="rounded-md border border-border bg-card px-2.5 py-1 font-mono text-xs text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
              >
                {sub.publication_did.slice(0, 18)}…{sub.publication_did.slice(-6)}
              </a>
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
            {#each pagedDocuments as doc (doc.uri)}
              <li class="flex flex-col gap-1 py-4">
                <div class="flex items-baseline justify-between gap-4">
                  <a
                    href="/?open={encodeURIComponent(doc.uri)}"
                    class="text-base font-medium underline-offset-4 hover:underline"
                  >
                    {doc.title || "無題の記事"}
                  </a>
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
          {#if totalPages > 1}
            <div class="flex items-center justify-between pt-2">
              <Button
                variant="outline"
                size="sm"
                disabled={currentPage <= 1}
                onclick={() => (currentPage = Math.max(1, currentPage - 1))}
              >
                前へ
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
                次へ
              </Button>
            </div>
          {/if}
        {/if}
      </section>
    </div>
  </main>
</div>
