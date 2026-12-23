<script lang="ts">
  import type { Editor } from "@tiptap/core";
  import { Button } from "#lib/components/ui/button";
  import { cn } from "#lib/utils";
  import { i18n } from "#lib/i18n.svelte";

  let { onRun }: { onRun: (command: (editor: Editor) => void) => void } = $props();

  const actions: { key: string; run: (editor: Editor) => void }[] = [
    { key: "addColumnBefore", run: (ed) => ed.chain().focus().addColumnBefore().run() },
    { key: "addColumnAfter", run: (ed) => ed.chain().focus().addColumnAfter().run() },
    { key: "deleteColumn", run: (ed) => ed.chain().focus().deleteColumn().run() },
    { key: "addRowBefore", run: (ed) => ed.chain().focus().addRowBefore().run() },
    { key: "addRowAfter", run: (ed) => ed.chain().focus().addRowAfter().run() },
    { key: "deleteRow", run: (ed) => ed.chain().focus().deleteRow().run() },
    { key: "delete", run: (ed) => ed.chain().focus().deleteTable().run() }
  ];
</script>

<div class="mb-2 flex flex-wrap items-center gap-0.5 rounded-md border border-border bg-muted/40 p-1">
  {#each actions as item (item.key)}
    <Button
      type="button"
      variant="ghost"
      size="sm"
      class={cn("h-6 px-1.5 text-[11px]", item.key === "delete" && "text-destructive")}
      onmousedown={(e) => {
        e.preventDefault();
        onRun(item.run);
      }}
    >{i18n.t(`table.${item.key}`)}</Button>
  {/each}
</div>
