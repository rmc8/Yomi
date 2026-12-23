<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { Editor } from "@tiptap/core";
  import StarterKit from "@tiptap/starter-kit";
  import Image from "@tiptap/extension-image";
  import Link from "@tiptap/extension-link";
  import { Markdown } from "tiptap-markdown";
  import { cn } from "$lib/utils";
  import Heading1Icon from "@lucide/svelte/icons/heading-1";
  import Heading2Icon from "@lucide/svelte/icons/heading-2";
  import Heading3Icon from "@lucide/svelte/icons/heading-3";
  import ImageIcon from "@lucide/svelte/icons/image";
  import LinkIcon from "@lucide/svelte/icons/link";
  import ListIcon from "@lucide/svelte/icons/list";
  import ListOrderedIcon from "@lucide/svelte/icons/list-ordered";
  import QuoteIcon from "@lucide/svelte/icons/quote";
  import CodeIcon from "@lucide/svelte/icons/code";
  import MinusIcon from "@lucide/svelte/icons/minus";
  import TextIcon from "@lucide/svelte/icons/type";

  interface Props {
    value: string;
    onChange: (next: string) => void;
  }

  interface SlashItem {
    id: string;
    label: string;
    description: string;
    keywords: string[];
    icon: typeof TextIcon;
    action: (editor: Editor) => void;
  }

  const SLASH_ITEMS: SlashItem[] = [
    {
      id: "paragraph",
      label: "段落",
      description: "通常のテキストブロック",
      keywords: ["p", "text", "paragraph", "テキスト"],
      icon: TextIcon,
      action: (ed) => ed.chain().focus().setParagraph().run()
    },
    {
      id: "h1",
      label: "見出し 1",
      description: "大きなセクション見出し",
      keywords: ["h1", "heading", "title", "見出し"],
      icon: Heading1Icon,
      action: (ed) => ed.chain().focus().toggleHeading({ level: 1 }).run()
    },
    {
      id: "h2",
      label: "見出し 2",
      description: "中くらいの見出し",
      keywords: ["h2", "heading", "見出し"],
      icon: Heading2Icon,
      action: (ed) => ed.chain().focus().toggleHeading({ level: 2 }).run()
    },
    {
      id: "h3",
      label: "見出し 3",
      description: "小さな見出し",
      keywords: ["h3", "heading", "見出し"],
      icon: Heading3Icon,
      action: (ed) => ed.chain().focus().toggleHeading({ level: 3 }).run()
    },
    {
      id: "bulletList",
      label: "箇条書きリスト",
      description: "点付きのリストを作成",
      keywords: ["ul", "list", "bullet", "リスト", "箇条書き"],
      icon: ListIcon,
      action: (ed) => ed.chain().focus().toggleBulletList().run()
    },
    {
      id: "orderedList",
      label: "番号付きリスト",
      description: "連番のリストを作成",
      keywords: ["ol", "list", "number", "番号"],
      icon: ListOrderedIcon,
      action: (ed) => ed.chain().focus().toggleOrderedList().run()
    },
    {
      id: "blockquote",
      label: "引用",
      description: "引用ブロックを挿入",
      keywords: ["quote", "blockquote", "引用"],
      icon: QuoteIcon,
      action: (ed) => ed.chain().focus().toggleBlockquote().run()
    },
    {
      id: "codeBlock",
      label: "コードブロック",
      description: "等幅のコードブロックを挿入",
      keywords: ["code", "pre", "コード"],
      icon: CodeIcon,
      action: (ed) => ed.chain().focus().toggleCodeBlock().run()
    },
    {
      id: "image",
      label: "画像",
      description: "URL から画像を挿入",
      keywords: ["image", "img", "photo", "画像"],
      icon: ImageIcon,
      action: (ed) => {
        const url = window.prompt("画像の URL を入力してください");
        if (url && url.trim()) {
          ed.chain().focus().setImage({ src: url.trim() }).run();
        }
      }
    },
    {
      id: "link",
      label: "リンク",
      description: "URL リンクを挿入",
      keywords: ["link", "url", "card", "リンク"],
      icon: LinkIcon,
      action: (ed) => {
        const url = window.prompt("リンク先の URL を入力してください");
        if (url && url.trim()) {
          const clean = url.trim();
          ed.chain()
            .focus()
            .insertContent(`<a href="${clean}">${clean}</a>`)
            .run();
        }
      }
    },
    {
      id: "divider",
      label: "区切り線",
      description: "水平線でセクションを区切る",
      keywords: ["hr", "divider", "line", "区切り"],
      icon: MinusIcon,
      action: (ed) => ed.chain().focus().setHorizontalRule().run()
    }
  ];

  let { value, onChange }: Props = $props();

  let container = $state<HTMLElement | null>(null);
  let element = $state<HTMLElement | null>(null);
  let editor = $state<Editor | null>(null);
  let lastEmitted = "";

  // Slash command menu state
  let slashOpen = $state(false);
  let slashQuery = $state("");
  let slashRange = $state<{ from: number; to: number } | null>(null);
  let slashIndex = $state(0);
  let slashPos = $state({ top: 0, left: 0 });

  const filteredItems = $derived.by(() => {
    const q = slashQuery.trim().toLowerCase();
    if (!q) return SLASH_ITEMS;
    return SLASH_ITEMS.filter(
      (item) =>
        item.label.toLowerCase().includes(q) ||
        item.description.toLowerCase().includes(q) ||
        item.keywords.some((k) => k.toLowerCase().includes(q))
    );
  });

  function getMarkdown(instance: Editor): string {
    const storage = instance.storage as unknown as {
      markdown?: { getMarkdown?: () => string };
    };
    return storage.markdown?.getMarkdown?.() ?? "";
  }

  function closeSlash() {
    slashOpen = false;
    slashQuery = "";
    slashRange = null;
    slashIndex = 0;
  }

  function updateSlashMenu(instance: Editor) {
    const { selection } = instance.state;
    if (!selection.empty) {
      closeSlash();
      return;
    }

    const fromPos = selection.$from;
    const textBefore = fromPos.parent.textBetween(0, fromPos.parentOffset, "\n", "\0");
    const match = textBefore.match(/(?:^|\s)\/([^\s/]*)$/);

    if (!match) {
      closeSlash();
      return;
    }

    const query = match[1] ?? "";
    const from = fromPos.pos - query.length - 1;
    const to = fromPos.pos;

    slashRange = { from, to };
    slashQuery = query;
    slashIndex = 0;

    if (container) {
      const coords = instance.view.coordsAtPos(fromPos.pos);
      const rect = container.getBoundingClientRect();
      slashPos = {
        top: coords.bottom - rect.top + 6,
        left: Math.max(0, Math.min(coords.left - rect.left, Math.max(0, rect.width - 280)))
      };
    }

    slashOpen = true;
  }

  function applySlashItem(item: SlashItem) {
    if (!editor || !slashRange) return;
    const range = slashRange;
    closeSlash();
    editor.chain().focus().deleteRange(range).run();
    item.action(editor);
  }

  onMount(() => {
    if (!element) return;
    lastEmitted = value;
    editor = new Editor({
      element,
      extensions: [
        StarterKit,
        Image.configure({ inline: false }),
        Link.configure({ openOnClick: false, autolink: true }),
        Markdown
      ],
      content: value,
      editorProps: {
        attributes: {
          class:
            "prose-yomi min-h-[28rem] w-full max-w-none cursor-text py-2 focus:outline-none"
        },
        handleKeyDown: (_view, event) => {
          if (!slashOpen || filteredItems.length === 0) return false;
          if (event.key === "ArrowDown") {
            event.preventDefault();
            slashIndex = (slashIndex + 1) % filteredItems.length;
            return true;
          }
          if (event.key === "ArrowUp") {
            event.preventDefault();
            slashIndex = (slashIndex - 1 + filteredItems.length) % filteredItems.length;
            return true;
          }
          if (event.key === "Enter" || event.key === "Tab") {
            event.preventDefault();
            const target = filteredItems[slashIndex];
            if (target) applySlashItem(target);
            return true;
          }
          if (event.key === "Escape") {
            event.preventDefault();
            closeSlash();
            return true;
          }
          return false;
        }
      },
      onUpdate: ({ editor: instance }) => {
        const md = getMarkdown(instance);
        lastEmitted = md;
        onChange(md);
        updateSlashMenu(instance);
      },
      onSelectionUpdate: ({ editor: instance }) => {
        updateSlashMenu(instance);
      }
    });
  });

  $effect(() => {
    if (editor && value !== lastEmitted) {
      lastEmitted = value;
      editor.commands.setContent(value, { emitUpdate: false });
    }
  });

  onDestroy(() => {
    editor?.destroy();
    editor = null;
  });
</script>

<div bind:this={container} class="relative min-h-[28rem] w-full">
  {#if !value.trim()}
    <p class="pointer-events-none absolute top-2 left-0 text-sm text-muted-foreground/70">
      本文を入力… 「/」でブロックを挿入
    </p>
  {/if}

  <div bind:this={element} class="min-h-[28rem] w-full"></div>

  {#if slashOpen && filteredItems.length > 0}
    <div
      class="absolute z-50 w-64 overflow-hidden rounded-lg border border-border bg-popover p-1 text-popover-foreground shadow-lg"
      style="top: {slashPos.top}px; left: {slashPos.left}px;"
      role="listbox"
      aria-label="ブロックを挿入"
    >
      {#each filteredItems as item, idx (item.id)}
        <button
          type="button"
          role="option"
          aria-selected={idx === slashIndex}
          class={cn(
            "flex w-full items-center gap-2.5 rounded-md px-2.5 py-2 text-left text-sm transition-colors",
            idx === slashIndex ? "bg-accent text-accent-foreground" : "hover:bg-accent/60"
          )}
          onmousedown={(e) => {
            e.preventDefault();
            applySlashItem(item);
          }}
        >
          <div class="flex size-7 shrink-0 items-center justify-center rounded border border-border bg-background">
            <item.icon class="size-3.5 text-muted-foreground" />
          </div>
          <div class="flex min-w-0 flex-col">
            <span class="truncate text-xs font-medium">{item.label}</span>
            <span class="truncate text-[11px] text-muted-foreground">{item.description}</span>
          </div>
        </button>
      {/each}
    </div>
  {/if}
</div>
