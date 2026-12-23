<script lang="ts">
  import { Button } from "#lib/components/ui/button";
  import * as Dialog from "#lib/components/ui/dialog";
  import { i18n } from "#lib/i18n.svelte";

  const SHORTCUTS = [
    { keys: "/", label: "shortcuts.search" },
    { keys: "r", label: "shortcuts.random" },
    { keys: "g", label: "shortcuts.discover" },
    { keys: "f", label: "shortcuts.following" },
    { keys: "u", label: "shortcuts.unread" },
    { keys: "b", label: "shortcuts.bookmarked" },
    { keys: "Esc", label: "shortcuts.back" },
    { keys: "?", label: "shortcuts.help" }
  ];

  let { open = $bindable() }: { open: boolean } = $props();
</script>

<Dialog.Root bind:open>
  <Dialog.Content class="sm:max-w-sm">
    <Dialog.Header>
      <Dialog.Title>{i18n.t("shortcuts.title")}</Dialog.Title>
    </Dialog.Header>
    <ul class="flex flex-col gap-2 py-2 text-sm">
      {#each SHORTCUTS as item (item.keys)}
        <li class="flex items-center justify-between gap-3">
          <span class="text-muted-foreground">{i18n.t(item.label)}</span>
          <kbd class="rounded border border-border bg-muted px-1.5 py-0.5 font-mono text-xs">
            {item.keys}
          </kbd>
        </li>
      {/each}
    </ul>
    <Dialog.Footer>
      <Button type="button" variant="outline" onclick={() => (open = false)}>
        {i18n.t("action.close")}
      </Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
