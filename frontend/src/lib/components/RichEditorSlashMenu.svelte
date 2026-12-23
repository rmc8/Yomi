<script lang="ts">
  import { cn } from "#lib/utils";
  import { i18n } from "#lib/i18n.svelte";
  import type { SlashItem } from "#lib/rich-editor";

  let {
    items,
    index,
    top,
    left,
    above,
    onSelect
  }: {
    items: SlashItem[];
    index: number;
    top: number;
    left: number;
    above: boolean;
    onSelect: (item: SlashItem) => void;
  } = $props();
</script>

<div
  class="absolute z-50 max-h-72 w-64 overflow-y-auto rounded-lg border border-border bg-popover p-1 text-popover-foreground shadow-lg"
  style="top: {top}px; left: {left}px;{above ? ' transform: translateY(-100%);' : ''}"
  role="listbox"
  aria-label={i18n.t("editor.insertBlock")}
>
  {#each items as item, idx (item.id)}
    <button
      id={`slash-item-${item.id}`}
      type="button"
      role="option"
      aria-selected={idx === index}
      class={cn(
        "flex w-full items-center gap-2.5 rounded-md px-2.5 py-2 text-left text-sm transition-colors",
        idx === index ? "bg-accent text-accent-foreground" : "hover:bg-accent/60"
      )}
      onmousedown={(e) => {
        e.preventDefault();
        onSelect(item);
      }}
    >
      <div class="flex size-7 shrink-0 items-center justify-center rounded border border-border bg-background">
        <item.icon class="size-3.5 text-muted-foreground" />
      </div>
      <div class="flex min-w-0 flex-col">
        <span class="truncate text-xs font-medium">{i18n.t(`block.${item.id}.label`)}</span>
        <span class="truncate text-[11px] text-muted-foreground">{i18n.t(`block.${item.id}.description`)}</span>
      </div>
    </button>
  {/each}
</div>
