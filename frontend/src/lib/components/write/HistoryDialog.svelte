<script lang="ts">
  import { Button } from "#lib/components/ui/button";
  import * as Dialog from "#lib/components/ui/dialog";
  import * as Empty from "#lib/components/ui/empty";
  import { i18n } from "#lib/i18n.svelte";
  import { formatWriteDate } from "#lib/write-utils";
  import type { DraftVersion } from "#lib/types";

  let {
    open = $bindable(),
    versions,
    onRestore
  }: {
    open: boolean;
    versions: DraftVersion[];
    onRestore: (versionId: string) => void | Promise<void>;
  } = $props();
</script>

<Dialog.Root bind:open>
  <Dialog.Content class="max-h-[80vh] overflow-y-auto sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>{i18n.t("write.historyTitle")}</Dialog.Title>
      <Dialog.Description>{i18n.t("write.historyDescription")}</Dialog.Description>
    </Dialog.Header>
    {#if versions.length === 0}
      <Empty.Root class="border-0 p-4">
        <Empty.Header class="gap-1">
          <Empty.Description class="text-xs">
            {i18n.t("write.historyEmpty")}
          </Empty.Description>
        </Empty.Header>
      </Empty.Root>
    {:else}
      <ul class="flex max-h-80 flex-col divide-y divide-border overflow-y-auto">
        {#each versions as version (version.id)}
          <li class="flex items-center justify-between gap-3 py-2">
            <div class="flex min-w-0 flex-col">
              <span class="truncate text-sm font-medium">
                {version.title || i18n.t("write.untitledDraft")}
              </span>
              <span class="text-[11px] text-muted-foreground tabular-nums">
                {formatWriteDate(version.created_at)} · {i18n.t("common.chars", { count: version.body_markdown.length })}
              </span>
            </div>
            <Button
              type="button"
              variant="outline"
              size="sm"
              class="h-7 shrink-0 px-2.5 text-xs"
              onclick={() => void onRestore(version.id)}
            >
              {i18n.t("write.restore")}
            </Button>
          </li>
        {/each}
      </ul>
    {/if}
    <Dialog.Footer>
      <Button type="button" variant="outline" onclick={() => (open = false)}>{i18n.t("action.close")}</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
