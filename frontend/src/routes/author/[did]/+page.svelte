<script lang="ts">
  import { onMount } from "svelte";
  import { page } from "$app/state";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { Button } from "#lib/components/ui/button";
  import { Badge } from "#lib/components/ui/badge";
  import { Separator } from "#lib/components/ui/separator";
  import { Skeleton } from "#lib/components/ui/skeleton";
  import * as Select from "#lib/components/ui/select";
  import { i18n } from "#lib/i18n.svelte";
  import ArrowLeftIcon from "@lucide/svelte/icons/arrow-left";
  import ExternalLinkIcon from "@lucide/svelte/icons/external-link";
  import RefreshCwIcon from "@lucide/svelte/icons/refresh-cw";
  import VolumeXIcon from "@lucide/svelte/icons/volume-x";
  import {
    addMutedActor,
    formatError,
    getActorProfile,
    getRecentPosts,
    listAccounts,
    listDocuments,
    listMutedActors,
    listPublications,
    listSubscriptions,
    reconcileAuthor,
    removeMutedActor,
    subscribePublication,
    syncActor,
    unsubscribePublication,
    syncSubscriptions,
    type ActorProfile,
    type BskyPost,
    type PublicationRecord,
    type SubscriptionRecord
  } from "#lib/api";
  import type { DocumentRecord } from "#lib/types";

  const PAGE_SIZE = 20;
  const did = $derived(decodeURIComponent(page.params.did ?? ""));

  let publications = $state<PublicationRecord[]>([]);
  let documents = $state<DocumentRecord[]>([]);
  let subscriptions = $state<SubscriptionRecord[]>([]);
  let profile = $state<ActorProfile | null>(null);
  let posts = $state<BskyPost[]>([]);
  let mutedDids = $state<string[]>([]);
  let activeAccountDid = $state<string | null>(null);
  let subscribedUris = $state<string[]>([]);
  let mySubscriptions = $state<SubscriptionRecord[]>([]);
  let subscribingUri = $state<string | null>(null);
  let sourceFilter = $state("all");
  let monthFilter = $state("all");
  let currentPage = $state(1);
  let loading = $state(true);
  let syncing = $state(false);
  let statusMessage = $state<string | null>(null);

  const isSelf = $derived(activeAccountDid !== null && activeAccountDid === did);
  const isMuted = $derived(mutedDids.includes(did));

  const handle = $derived(documents.find((d) => d.author_handle)?.author_handle ?? null);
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

  async function handleSubscribe(pubUri: string) {
    subscribingUri = pubUri;
    statusMessage = null;
    try {
      await subscribePublication(pubUri);
      if (!subscribedUris.includes(pubUri)) {
        subscribedUris = [...subscribedUris, pubUri];
      }
      await loadMySubscriptions();
      void syncSubscriptions().catch(() => {});
    } catch (err) {
      statusMessage = i18n.t("author.subscribeFailed", { error: formatError(err) });
    } finally {
      subscribingUri = null;
    }
  }

  async function loadMySubscriptions() {
    if (!activeAccountDid) {
      mySubscriptions = [];
      return;
    }
    try {
      mySubscriptions = await listSubscriptions(activeAccountDid);
    } catch {
      mySubscriptions = [];
    }
  }

  async function handleUnsubscribe(pubUri: string) {
    const sub = mySubscriptions.find((s) => s.publication_uri === pubUri);
    if (!sub) return;
    subscribingUri = pubUri;
    statusMessage = null;
    try {
      await unsubscribePublication(sub.uri, pubUri);
      subscribedUris = subscribedUris.filter((u) => u !== pubUri);
      await loadMySubscriptions();
    } catch (err) {
      statusMessage = i18n.t("author.unsubscribeFailed", { error: formatError(err) });
    } finally {
      subscribingUri = null;
    }
  }

  async function toggleMute() {
    statusMessage = null;
    try {
      if (isMuted) {
        await removeMutedActor(did);
        mutedDids = mutedDids.filter((d) => d !== did);
      } else {
        await addMutedActor(did, handle ?? profile?.handle ?? null);
        mutedDids = [...mutedDids, did];
      }
    } catch (err) {
      statusMessage = i18n.t("author.muteFailed", { error: formatError(err) });
    }
  }

  async function handleReconcile() {
    syncing = true;
    statusMessage = null;
    try {
      const report = await reconcileAuthor(did);
      await loadAuthor(false);
      statusMessage = i18n.t("author.reconcileResult", {
        remote: report.remote,
        local: report.local,
        missing: report.missing_local,
        stale: report.stale_local
      });
    } catch (err) {
      statusMessage = i18n.t("author.reconcileFailed", { error: formatError(err) });
    } finally {
      syncing = false;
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
      const [pubs, docs, subs, prof, recentPosts, muted] = await Promise.all([
        listPublications(did),
        listDocuments({
          scope: "all",
          author_did: did,
          include_future: true,
          limit: 5000
        }),
        listSubscriptions(did).catch(() => [] as SubscriptionRecord[]),
        getActorProfile(did).catch(() => null),
        getRecentPosts(did, 10).catch(() => [] as BskyPost[]),
        listMutedActors().catch(() => [] as { did: string }[])
      ]);
      publications = pubs;
      documents = docs;
      subscriptions = subs;
      profile = prof;
      posts = recentPosts;
      mutedDids = muted.map((m) => m.did);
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
    return d.toLocaleDateString(i18n.locale, {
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
    await Promise.all([loadAuthor(false), loadMySubscriptions()]);
    subscribedUris = mySubscriptions.map((s) => s.publication_uri);
  });
</script>

<div class="flex h-screen flex-col overflow-hidden bg-background text-foreground">
  <header class="flex h-16 shrink-0 items-center justify-between gap-4 border-b border-border px-6">
    <div class="flex items-center gap-3">
      <Button variant="ghost" size="sm" href="/">
        <ArrowLeftIcon data-icon="inline-start" />
        {i18n.t("action.list")}
      </Button>
      <Separator orientation="vertical" class="h-4" />
      <span class="truncate text-sm font-medium">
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
        {syncing ? "..." : i18n.t("author.sync")}
      </Button>
      <Button
        variant="outline"
        size="sm"
        disabled={syncing}
        onclick={() => void handleReconcile()}
      >
        {i18n.t("author.reconcile")}
      </Button>
      {#if activeAccountDid && !isSelf}
        <Button
          variant={isMuted ? "secondary" : "outline"}
          size="sm"
          onclick={() => void toggleMute()}
        >
          <VolumeXIcon data-icon="inline-start" />
          {isMuted ? i18n.t("author.unmute") : i18n.t("author.mute")}
        </Button>
      {/if}
      <Button
        variant="outline"
        size="sm"
        onclick={() => void openUrl(`https://bsky.app/profile/${handle ?? did}`)}
      >
        <ExternalLinkIcon data-icon="inline-start" />
        {i18n.t("author.openBluesky")}
      </Button>
    </div>
  </header>

  <main class="flex-1 overflow-y-auto">
    <div class="mx-auto flex max-w-5xl flex-col gap-6 px-8 py-10">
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
          <h1 class="text-balance text-2xl font-bold tracking-[-0.01em]">
            {profile?.displayName || (profile?.handle ? `@${profile.handle}` : handle ? `@${handle}` : i18n.t("author.profileFallback"))}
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
                      disabled={
                        subscribingUri === pub.uri ||
                        (subscribedUris.includes(pub.uri) &&
                          !mySubscriptions.some((s) => s.publication_uri === pub.uri))
                      }
                      onclick={() => {
                        if (subscribedUris.includes(pub.uri)) {
                          void handleUnsubscribe(pub.uri);
                        } else {
                          void handleSubscribe(pub.uri);
                        }
                      }}
                    >
                      {subscribedUris.includes(pub.uri)
                        ? i18n.t("author.unsubscribe")
                        : subscribingUri === pub.uri
                          ? "..."
                          : i18n.t("author.subscribe")}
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
            {i18n.t("author.subscribedCount", { count: subscriptions.length })}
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

      {#if posts.length > 0}
        <section class="flex flex-col gap-3">
          <h2 class="text-sm font-medium text-muted-foreground">{i18n.t("author.posts")}</h2>
          <ul class="flex flex-col gap-2">
            {#each posts as post (post.uri)}
              <li class="rounded-lg border border-border bg-card p-3">
                <button
                  type="button"
                  class="w-full text-left"
                  onclick={() => {
                    const rkey = post.uri.split("/").pop();
                    void openUrl(
                      rkey
                        ? `https://bsky.app/profile/${profile?.handle ?? did}/post/${rkey}`
                        : `https://bsky.app/profile/${profile?.handle ?? did}`
                    );
                  }}
                >
                  <p class="whitespace-pre-line text-sm leading-relaxed">{post.text}</p>
                  <span class="mt-1 block text-xs text-muted-foreground tabular-nums">
                    {formatDate(post.created_at)}
                  </span>
                </button>
              </li>
            {/each}
          </ul>
        </section>
      {/if}

      <Separator />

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
    </div>
  </main>
</div>
