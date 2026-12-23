<script lang="ts">
  import { onMount } from "svelte";
  import { page } from "$app/state";
  import { Button } from "#lib/components/ui/button";
  import { Input } from "#lib/components/ui/input";
  import { Skeleton } from "#lib/components/ui/skeleton";
  import { i18n } from "#lib/i18n.svelte";
  import {
    formatError,
    getActorProfile,
    getActorProfiles,
    listSubscriptions,
    type ActorProfile,
    type SubscriptionRecord
  } from "#lib/api";
  import ArrowLeftIcon from "@lucide/svelte/icons/arrow-left";
  import SearchIcon from "@lucide/svelte/icons/search";

  const PAGE_SIZE = 24;

  const did = $derived(decodeURIComponent(page.params.did ?? ""));

  let subscriptions = $state<SubscriptionRecord[]>([]);
  let profiles = $state<Record<string, ActorProfile>>({});
  let owner = $state<ActorProfile | null>(null);
  let loading = $state(true);
  let statusMessage = $state<string | null>(null);
  let searchQuery = $state("");
  let currentPage = $state(1);

  const filteredSubscriptions = $derived.by(() => {
    const query = searchQuery.trim().toLowerCase().replace(/^@/, "");
    if (!query) return subscriptions;
    return subscriptions.filter((sub) => {
      const profile = profiles[sub.publication_did];
      return [sub.publication_did, profile?.handle ?? "", profile?.displayName ?? ""].some(
        (value) => value.toLowerCase().includes(query)
      );
    });
  });
  const totalPages = $derived(
    Math.max(1, Math.ceil(filteredSubscriptions.length / PAGE_SIZE))
  );
  const pagedSubscriptions = $derived(
    filteredSubscriptions
      .slice((currentPage - 1) * PAGE_SIZE, currentPage * PAGE_SIZE)
      .map((sub) => ({
        ...sub,
        profile: profiles[sub.publication_did] ?? null
      }))
  );

  function shortDid(value: string): string {
    return value.length > 28 ? `${value.slice(0, 18)}…${value.slice(-6)}` : value;
  }

  onMount(async () => {
    if (!did) {
      loading = false;
      return;
    }
    try {
      const subs = await listSubscriptions(did);
      subscriptions = subs;
      owner = await getActorProfile(did).catch(() => null);
      const uniqueDids = [...new Set(subs.map((s) => s.publication_did).filter(Boolean))];
      if (uniqueDids.length > 0) {
        try {
          const fetched = await getActorProfiles(uniqueDids);
          profiles = Object.fromEntries(fetched.map((profile) => [profile.did, profile]));
        } catch {
          profiles = {};
        }
      }
    } catch (err) {
      statusMessage = formatError(err);
    } finally {
      loading = false;
    }
  });
</script>

<div class="flex h-screen flex-col overflow-hidden bg-background text-foreground">
  <header class="flex h-16 shrink-0 items-center justify-between gap-4 border-b border-border px-6">
    <div class="flex min-w-0 items-center gap-3">
      <Button variant="ghost" size="sm" href="/author/{encodeURIComponent(did)}">
        <ArrowLeftIcon data-icon="inline-start" />
        <span class="truncate">{owner?.handle ? `@${owner.handle}` : i18n.t("author.profileFallback")}</span>
      </Button>
    </div>
  </header>

  <main class="flex-1 overflow-y-auto">
    <div class="mx-auto flex max-w-5xl flex-col gap-6 px-8 py-10">
      <div class="flex flex-wrap items-end justify-between gap-4">
        <div class="flex items-baseline gap-2.5">
          <h1 class="text-xl font-medium">{i18n.t("subscriptions.title")}</h1>
          <span class="text-xs text-muted-foreground tabular-nums">
            {i18n.t("common.count", { count: filteredSubscriptions.length })}
          </span>
        </div>
        <div class="relative w-full sm:w-64">
          <SearchIcon
            class="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground"
          />
          <Input
            type="search"
            placeholder={i18n.t("subscriptions.searchPlaceholder")}
            class="pl-8"
            bind:value={searchQuery}
            oninput={() => (currentPage = 1)}
          />
        </div>
      </div>

      {#if statusMessage}
        <p class="text-sm text-destructive">{statusMessage}</p>
      {:else if loading}
        <div class="grid gap-3 sm:grid-cols-2">
          {#each Array(6) as _}
            <Skeleton class="h-16 w-full" />
          {/each}
        </div>
      {:else if subscriptions.length === 0}
        <p class="text-sm text-muted-foreground">{i18n.t("subscriptions.empty")}</p>
      {:else if filteredSubscriptions.length === 0}
        <p class="text-sm text-muted-foreground">{i18n.t("subscriptions.noResults")}</p>
      {:else}
        <div class="grid gap-3 sm:grid-cols-2">
          {#each pagedSubscriptions as sub (sub.uri)}
            <a
              href="/author/{encodeURIComponent(sub.publication_did)}"
              class="flex min-w-0 flex-col gap-0.5 rounded-lg border border-border bg-card p-4 transition-colors hover:bg-accent"
              title={sub.profile ? `@${sub.profile.handle}` : sub.publication_did}
            >
              <span class="truncate text-sm font-medium">
                {sub.profile?.handle ? `@${sub.profile.handle}` : shortDid(sub.publication_did)}
              </span>
              {#if sub.profile?.displayName}
                <span class="truncate text-xs text-muted-foreground">{sub.profile.displayName}</span>
              {/if}
            </a>
          {/each}
        </div>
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
    </div>
  </main>
</div>
