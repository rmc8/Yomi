<script lang="ts">
  import { Button } from "#lib/components/ui/button";
  import { Input } from "#lib/components/ui/input";
  import * as Dialog from "#lib/components/ui/dialog";
  import SearchIcon from "@lucide/svelte/icons/search";
  import RefreshCwIcon from "@lucide/svelte/icons/refresh-cw";
  import { i18n } from "#lib/i18n.svelte";
  import { formatError, searchActors, syncActor } from "#lib/api";
  import type { ActorSearchResult } from "#lib/types";

  let {
    open = $bindable(),
    onSynced
  }: {
    open: boolean;
    onSynced?: () => void | Promise<void>;
  } = $props();

  let syncHandle = $state("");
  let syncing = $state(false);
  let syncStatus = $state<string | null>(null);
  let actorResults = $state<ActorSearchResult[]>([]);
  let searchingActors = $state(false);

  async function handleSync(targetOverride?: string) {
    const target = (targetOverride ?? syncHandle).trim();
    if (!target) return;
    syncing = true;
    syncStatus = null;
    try {
      const count = await syncActor(target);
      syncStatus = i18n.t("status.synced", { target, count });
      await onSynced?.();
    } catch (err) {
      syncStatus = i18n.t("status.syncFailed", { error: formatError(err) });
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
        syncStatus = i18n.t("status.accountNotFound");
      }
    } catch (err) {
      syncStatus = i18n.t("status.searchFailed", { error: formatError(err) });
    } finally {
      searchingActors = false;
    }
  }
</script>

<Dialog.Root bind:open>
  <Dialog.Content>
    <Dialog.Header>
      <Dialog.Title>{i18n.t("sync.title")}</Dialog.Title>
      <Dialog.Description>
        {i18n.t("sync.description")}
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
          placeholder={i18n.t("sync.placeholder")}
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
          {searchingActors ? i18n.t("sync.searching") : i18n.t("sync.find")}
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
                {i18n.t("sync.syncOne")}
              </Button>
            </li>
          {/each}
        </ul>
      {/if}

      {#if syncStatus}
        <p class="text-sm text-muted-foreground">{syncStatus}</p>
      {/if}
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (open = false)}>
          {i18n.t("sync.close")}
        </Button>
        <Button type="submit" disabled={syncing}>
          <RefreshCwIcon data-icon="inline-start" />
          {syncing ? i18n.t("sync.syncing") : i18n.t("sync.sync")}
        </Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
