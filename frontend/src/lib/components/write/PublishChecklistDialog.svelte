<script lang="ts">
  import * as AlertDialog from "#lib/components/ui/alert-dialog";
  import { i18n } from "#lib/i18n.svelte";

  interface ChecklistItem {
    key?: string;
    label: string;
    ok: boolean;
    required: boolean;
  }

  let {
    open = $bindable(),
    editingRemoteUri,
    checklist,
    canPublish,
    publishing,
    scheduledAt,
    onPublish
  }: {
    open: boolean;
    editingRemoteUri: string | null;
    checklist: ChecklistItem[];
    canPublish: boolean;
    publishing: boolean;
    scheduledAt: string;
    onPublish: () => void | Promise<void>;
  } = $props();
</script>

<AlertDialog.Root bind:open>
  <AlertDialog.Content>
    <AlertDialog.Header>
      <AlertDialog.Title>
        {editingRemoteUri ? i18n.t("write.confirmUpdate") : i18n.t("write.confirmPublish")}
      </AlertDialog.Title>
      <AlertDialog.Description>
        {i18n.t("write.confirmDescription")}
      </AlertDialog.Description>
    </AlertDialog.Header>
    <ul class="flex flex-col gap-2 py-2 text-sm">
      {#each checklist as item (item.label)}
        <li class="flex flex-col gap-0.5">
          <div class="flex items-center gap-2">
            <span class={item.ok ? "text-primary" : item.required ? "text-destructive" : "text-muted-foreground"}>
              {item.ok ? "✓" : item.required ? "✗" : "–"}
            </span>
            <span class={item.ok ? "" : item.required ? "text-destructive" : "text-muted-foreground"}>
              {item.label}{item.required ? "" : i18n.t("write.optional")}
            </span>
          </div>
          {#if item.key === "schedule" && scheduledAt}
            <span class="pl-5 text-xs text-muted-foreground">{i18n.t("write.scheduleNotice")}</span>
          {/if}
        </li>
      {/each}
    </ul>
    <AlertDialog.Footer>
      <AlertDialog.Cancel>{i18n.t("bookmark.cancel")}</AlertDialog.Cancel>
      <AlertDialog.Action disabled={!canPublish || publishing} onclick={() => void onPublish()}>
        {editingRemoteUri ? i18n.t("write.actionUpdate") : i18n.t("write.actionPublish")}
      </AlertDialog.Action>
    </AlertDialog.Footer>
  </AlertDialog.Content>
</AlertDialog.Root>
