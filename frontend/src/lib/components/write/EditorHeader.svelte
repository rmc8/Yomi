<script lang="ts">
  import { Button } from "#lib/components/ui/button";
  import { Separator } from "#lib/components/ui/separator";
  import { Spinner } from "#lib/components/ui/spinner";
  import * as Tabs from "#lib/components/ui/tabs";
  import { i18n } from "#lib/i18n.svelte";
  import ArrowLeftIcon from "@lucide/svelte/icons/arrow-left";
  import PlusIcon from "@lucide/svelte/icons/plus";
  import SaveIcon from "@lucide/svelte/icons/save";
  import SendIcon from "@lucide/svelte/icons/send";
  import Trash2Icon from "@lucide/svelte/icons/trash-2";

  let {
    mode = $bindable(),
    selectedId,
    editingRemoteUri,
    saving,
    publishing,
    isReadOnly,
    onNew,
    onHistory,
    onDelete,
    onSave,
    onPublish
  }: {
    mode: "block" | "edit" | "preview";
    selectedId: string | null;
    editingRemoteUri: string | null;
    saving: boolean;
    publishing: boolean;
    isReadOnly: boolean;
    onNew: () => void;
    onHistory: () => void | Promise<void>;
    onDelete: () => void | Promise<void>;
    onSave: () => void | Promise<void>;
    onPublish: () => void;
  } = $props();
</script>

<header class="flex h-16 shrink-0 items-center justify-between gap-4 border-b border-border px-6">
  <div class="flex items-center gap-3">
    <Button variant="ghost" size="sm" href="/">
      <ArrowLeftIcon data-icon="inline-start" />
      {i18n.t("action.list")}
    </Button>
    <Separator orientation="vertical" class="h-4" />
    <span class="text-sm font-medium">{i18n.t("write.heading")}</span>
  </div>

  <div class="flex items-center gap-3">
    <Tabs.Root bind:value={mode}>
      <Tabs.List>
        <Tabs.Trigger value="block">{i18n.t("write.block")}</Tabs.Trigger>
        <Tabs.Trigger value="edit">{i18n.t("write.markdown")}</Tabs.Trigger>
        <Tabs.Trigger value="preview">{i18n.t("write.preview")}</Tabs.Trigger>
      </Tabs.List>
    </Tabs.Root>

    <Button variant="outline" size="sm" onclick={onNew}>
      <PlusIcon data-icon="inline-start" />
      {i18n.t("action.new")}
    </Button>

    {#if selectedId}
      <Button variant="outline" size="sm" onclick={() => void onHistory()}>
        {i18n.t("action.history")}
      </Button>
    {/if}

    {#if selectedId || editingRemoteUri}
      <Button variant="outline" size="sm" onclick={() => void onDelete()}>
        <Trash2Icon data-icon="inline-start" />
        {i18n.t("action.delete")}
      </Button>
    {/if}

    <Button
      variant="outline"
      size="sm"
      disabled={saving || isReadOnly}
      onclick={() => void onSave()}
    >
      {#if saving}
        <Spinner data-icon="inline-start" />
      {:else}
        <SaveIcon data-icon="inline-start" />
      {/if}
      {i18n.t("action.save")}
    </Button>

    <Button size="sm" disabled={publishing || isReadOnly} onclick={onPublish}>
      {#if publishing}
        <Spinner data-icon="inline-start" />
      {:else}
        <SendIcon data-icon="inline-start" />
      {/if}
      {editingRemoteUri ? i18n.t("action.update") : i18n.t("action.publish")}
    </Button>
  </div>
</header>
