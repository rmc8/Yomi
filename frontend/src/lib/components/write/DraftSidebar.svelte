<script lang="ts">
  import { cn } from "#lib/utils";
  import { i18n } from "#lib/i18n.svelte";
  import { deliveryPublications, PDS_ONLY_URI, publicationLabel } from "#lib/publication";
  import { formatWriteDate } from "#lib/write-utils";
  import { Separator } from "#lib/components/ui/separator";
  import * as Empty from "#lib/components/ui/empty";
  import * as Select from "#lib/components/ui/select";
  import * as Tabs from "#lib/components/ui/tabs";
  import type { PublicationRecord } from "#lib/api";
  import type { DocumentRecord, DraftRecord } from "#lib/types";

  let {
    drafts,
    publishedDocs,
    publications,
    selectedPublicationUri = $bindable(),
    selectedId,
    editingRemoteUri,
    activeAccountDid,
    onRefreshPublished,
    onOpenDraft,
    onOpenPublished
  }: {
    drafts: DraftRecord[];
    publishedDocs: DocumentRecord[];
    publications: PublicationRecord[];
    selectedPublicationUri: string;
    selectedId: string | null;
    editingRemoteUri: string | null;
    activeAccountDid: string;
    onRefreshPublished: (syncRemote?: boolean) => void | Promise<void>;
    onOpenDraft: (draft: DraftRecord) => void;
    onOpenPublished: (doc: DocumentRecord) => void | Promise<void>;
  } = $props();

  let sidebarTab = $state<"drafts" | "published">("drafts");
  const targetPublications = $derived(deliveryPublications(publications));
  const selectedPublicationLabel = $derived.by(() => {
    if (selectedPublicationUri === "all") return i18n.t("write.allPublications");
    if (selectedPublicationUri === PDS_ONLY_URI) return i18n.t("write.pdsOnly");
    const pub = targetPublications.find((p) => p.uri === selectedPublicationUri);
    return pub ? publicationLabel(pub) : i18n.t("write.publication");
  });
</script>

<aside class="flex w-64 shrink-0 flex-col border-r border-border bg-card/85">
  <div class="px-4 pb-2.5 pt-4">
    <Tabs.Root
      bind:value={sidebarTab}
      onValueChange={(v) => {
        if (v === "published") void onRefreshPublished(true);
      }}
    >
      <Tabs.List class="grid w-full grid-cols-2">
        <Tabs.Trigger value="drafts" class="text-xs">
          {i18n.t("write.draftsTab", { count: drafts.length })}
        </Tabs.Trigger>
        <Tabs.Trigger value="published" class="text-xs">
          {i18n.t("write.publishedTab", { count: publishedDocs.length })}
        </Tabs.Trigger>
      </Tabs.List>
    </Tabs.Root>
    {#if sidebarTab === "published" && targetPublications.length > 0}
      <div class="mt-2">
        <Select.Root type="single" bind:value={selectedPublicationUri}>
          <Select.Trigger
            size="sm"
            class="w-full text-xs"
            aria-label={i18n.t("write.publicationSwitchAria")}
          >
            {selectedPublicationLabel}
          </Select.Trigger>
          <Select.Content>
            <Select.Group>
              <Select.Item value="all" label={i18n.t("write.allPublications")}>
                {i18n.t("write.allPublications")}
              </Select.Item>
              {#each targetPublications as pub (pub.uri)}
                <Select.Item value={pub.uri} label={publicationLabel(pub)}>
                  {publicationLabel(pub)}
                </Select.Item>
              {/each}
            </Select.Group>
          </Select.Content>
        </Select.Root>
      </div>
    {/if}
  </div>
  <Separator />
  <div class="flex-1 overflow-y-auto">
    {#if sidebarTab === "drafts"}
      {#if drafts.length === 0}
        <Empty.Root class="border-0 p-4">
          <Empty.Header class="gap-1">
            <Empty.Description class="text-xs">
              {i18n.t("write.noDrafts")}
            </Empty.Description>
          </Empty.Header>
        </Empty.Root>
      {:else}
        <ul class="flex flex-col divide-y divide-border">
          {#each drafts as draft (draft.id)}
            <li>
              <button
                type="button"
                class={cn(
                  "group relative flex w-full flex-col gap-1 px-4 py-3 text-left transition-colors hover:bg-accent/50",
                  selectedId === draft.id && !editingRemoteUri && "bg-accent/80"
                )}
                onclick={() => onOpenDraft(draft)}
              >
                <span
                  aria-hidden="true"
                  class={cn(
                    "absolute inset-y-2 left-0 w-[2px] rounded-r-full bg-primary transition-opacity",
                    selectedId === draft.id && !editingRemoteUri
                      ? "opacity-100"
                      : "opacity-0 group-hover:opacity-40"
                  )}
                ></span>
                <span class="truncate pr-2 text-sm font-medium">
                  {draft.title || i18n.t("write.untitledDraft")}
                </span>
                <span class="text-[11px] text-muted-foreground tabular-nums">
                  {formatWriteDate(draft.updated_at)}
                </span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    {:else if publishedDocs.length === 0}
      <Empty.Root class="border-0 p-4">
        <Empty.Header class="gap-1">
          <Empty.Description class="text-xs">
            {activeAccountDid === "local"
              ? i18n.t("write.loginToSeePublished")
              : i18n.t("write.noPublished")}
          </Empty.Description>
        </Empty.Header>
      </Empty.Root>
    {:else}
      <ul class="flex flex-col divide-y divide-border">
        {#each publishedDocs as doc (doc.uri)}
          <li>
            <button
              type="button"
              class={cn(
                "group relative flex w-full flex-col gap-1 px-4 py-3 text-left transition-colors hover:bg-accent/50",
                editingRemoteUri === doc.uri && "bg-accent/80"
              )}
              onclick={() => void onOpenPublished(doc)}
            >
              <span
                aria-hidden="true"
                class={cn(
                  "absolute inset-y-2 left-0 w-[2px] rounded-r-full bg-primary transition-opacity",
                  editingRemoteUri === doc.uri
                    ? "opacity-100"
                    : "opacity-0 group-hover:opacity-40"
                )}
              ></span>
              <span class="truncate pr-2 text-sm font-medium">
                {doc.title || i18n.t("write.untitledArticle")}
              </span>
              <span class="truncate text-[11px] text-muted-foreground tabular-nums">
                {formatWriteDate(doc.published_at)}{doc.source_domain ? ` · ${doc.source_domain}` : ""}
              </span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</aside>
