<script lang="ts">
  import { onDestroy, onMount, tick } from "svelte";
  import { Editor } from "@tiptap/core";
  import StarterKit from "@tiptap/starter-kit";
  import Image from "@tiptap/extension-image";
  import Link from "@tiptap/extension-link";
  import { Table, TableCell, TableHeader, TableRow } from "@tiptap/extension-table";
  import { TaskItem, TaskList } from "@tiptap/extension-list";
  import { Markdown } from "tiptap-markdown";
  import { cn } from "#lib/utils";
  import { i18n } from "#lib/i18n.svelte";
  import { Button } from "#lib/components/ui/button";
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
  import BoldIcon from "@lucide/svelte/icons/bold";
  import ItalicIcon from "@lucide/svelte/icons/italic";
  import StrikethroughIcon from "@lucide/svelte/icons/strikethrough";
  import UnderlineIcon from "@lucide/svelte/icons/underline";
  import InlineCodeIcon from "@lucide/svelte/icons/square-code";
  import TableIcon from "@lucide/svelte/icons/table";
  import ListChecksIcon from "@lucide/svelte/icons/list-checks";
  import Undo2Icon from "@lucide/svelte/icons/undo-2";
  import Redo2Icon from "@lucide/svelte/icons/redo-2";
  import ExternalLinkIcon from "@lucide/svelte/icons/external-link";

  interface Props {
    value: string;
    onChange: (next: string) => void;
    onUploadImage?: (file: File) => Promise<string>;
  }

  interface SlashItem {
    id: string;
    keywords: string[];
    icon: typeof TextIcon;
    action: (editor: Editor) => void;
  }

  const SLASH_ITEMS: SlashItem[] = [
    {
      id: "paragraph",
      keywords: ["p", "text", "paragraph", "テキスト"],
      icon: TextIcon,
      action: (ed) => ed.chain().focus().setParagraph().run()
    },
    {
      id: "h1",
      keywords: ["h1", "heading", "title", "見出し"],
      icon: Heading1Icon,
      action: (ed) => ed.chain().focus().toggleHeading({ level: 1 }).run()
    },
    {
      id: "h2",
      keywords: ["h2", "heading", "見出し"],
      icon: Heading2Icon,
      action: (ed) => ed.chain().focus().toggleHeading({ level: 2 }).run()
    },
    {
      id: "h3",
      keywords: ["h3", "heading", "見出し"],
      icon: Heading3Icon,
      action: (ed) => ed.chain().focus().toggleHeading({ level: 3 }).run()
    },
    {
      id: "bulletList",
      keywords: ["ul", "list", "bullet", "リスト", "箇条書き"],
      icon: ListIcon,
      action: (ed) => ed.chain().focus().toggleBulletList().run()
    },
    {
      id: "orderedList",
      keywords: ["ol", "list", "number", "番号"],
      icon: ListOrderedIcon,
      action: (ed) => ed.chain().focus().toggleOrderedList().run()
    },
    {
      id: "blockquote",
      keywords: ["quote", "blockquote", "引用"],
      icon: QuoteIcon,
      action: (ed) => ed.chain().focus().toggleBlockquote().run()
    },
    {
      id: "codeBlock",
      keywords: ["code", "pre", "コード"],
      icon: CodeIcon,
      action: (ed) => ed.chain().focus().toggleCodeBlock().run()
    },
    {
      id: "image",
      keywords: ["image", "img", "photo", "画像"],
      icon: ImageIcon,
      action: () => {
        void openUrlPrompt("image");
      }
    },
    {
      id: "link",
      keywords: ["link", "url", "card", "リンク"],
      icon: LinkIcon,
      action: () => {
        void openUrlPrompt("link");
      }
    },
    {
      id: "taskList",
      keywords: ["task", "todo", "checkbox", "チェック", "タスク"],
      icon: ListChecksIcon,
      action: (ed) => ed.chain().focus().toggleTaskList().run()
    },
    {
      id: "table",
      keywords: ["table", "grid", "表"],
      icon: TableIcon,
      action: (ed) => ed.chain().focus().insertTable({ rows: 3, cols: 3, withHeaderRow: true }).run()
    },
    {
      id: "linkCard",
      keywords: ["card", "ogp", "preview", "リンクカード"],
      icon: ExternalLinkIcon,
      action: () => {
        void openUrlPrompt("card");
      }
    },
    {
      id: "divider",
      keywords: ["hr", "divider", "line", "区切り"],
      icon: MinusIcon,
      action: (ed) => ed.chain().focus().setHorizontalRule().run()
    }
  ];

  let { value, onChange, onUploadImage }: Props = $props();

  let container = $state<HTMLElement | null>(null);
  let element = $state<HTMLElement | null>(null);
  let editor = $state<Editor | null>(null);
  let lastEmitted = "";
  let dragActive = $state(false);
  let uploading = $state(false);

  function hasFiles(event: DragEvent): boolean {
    return Array.from(event.dataTransfer?.types ?? []).includes("Files");
  }

  function handleDragOver(event: DragEvent) {
    if (!onUploadImage || !hasFiles(event)) return;
    event.preventDefault();
    if (event.dataTransfer) event.dataTransfer.dropEffect = "copy";
    dragActive = true;
  }

  function handleDragLeave(event: DragEvent) {
    const next = event.relatedTarget as Node | null;
    if (!next || !container?.contains(next)) {
      dragActive = false;
    }
  }

  async function uploadDropped(event: DragEvent, pos: number) {
    if (!onUploadImage || !editor) return;
    const all = Array.from(event.dataTransfer?.files ?? []);
    if (all.length === 0) return;
    dragActive = false;
    const files = all.filter((file) => file.type.startsWith("image/"));
    const queue = files.length > 0 ? files : all.slice(0, 1);
    let insertPos = pos;
    uploading = true;
    try {
      for (const file of queue) {
        const url = await onUploadImage(file);
        const alt =
          file.name.replace(/\.[^.]+$/, "").replace(/[\[\]]/g, "").trim() || "image";
        if (!editor) break;
        editor
          .chain()
          .focus()
          .setTextSelection(insertPos)
          .setImage({ src: url, alt })
          .run();
        insertPos = editor.state.selection.to;
      }
    } catch {
      // The write page reports the upload failure in the shared status line.
    } finally {
      uploading = false;
    }
  }

  // Slash command menu state
  let slashOpen = $state(false);
  let slashQuery = $state("");
  let slashRange = $state<{ from: number; to: number } | null>(null);
  let slashIndex = $state(0);
  let slashPos = $state({ top: 0, left: 0 });
  let slashAbove = $state(false);

  // Inline URL entry for image / link / link-card slash commands
  type UrlPromptKind = "image" | "link" | "card";
  let toolbarTick = $state(0);
  let urlPrompt = $state<{ kind: UrlPromptKind; value: string } | null>(null);
  let urlInput = $state<HTMLInputElement | null>(null);
  let urlForm = $state<HTMLFormElement | null>(null);

  const filteredItems = $derived.by(() => {
    const q = slashQuery.trim().toLowerCase();
    if (!q) return SLASH_ITEMS;
    return SLASH_ITEMS.filter((item) => {
      const label = i18n.t(`block.${item.id}.label`).toLowerCase();
      const description = i18n.t(`block.${item.id}.description`).toLowerCase();
      return (
        label.includes(q) ||
        description.includes(q) ||
        item.keywords.some((k) => k.toLowerCase().includes(q))
      );
    });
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

  async function openUrlPrompt(kind: UrlPromptKind) {
    urlPrompt = { kind, value: "" };
    await tick();
    urlInput?.focus();
  }

  function closeUrlPrompt() {
    urlPrompt = null;
  }

  function cancelUrlPrompt() {
    urlPrompt = null;
    editor?.commands.focus();
  }

  function normalizeUrl(raw: string, allowMailto: boolean): string | null {
    const value = raw.trim();
    if (!value) return null;
    if (/^https?:\/\//i.test(value)) return value;
    if (allowMailto && /^mailto:/i.test(value)) return value;
    if (/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(value)) return null;
    return `https://${value}`;
  }

  function submitUrlPrompt(event: SubmitEvent) {
    event.preventDefault();
    if (!editor || !urlPrompt) return;
    const url = normalizeUrl(urlPrompt.value, urlPrompt.kind === "link" || urlPrompt.kind === "card");
    if (!url) return;
    const kind = urlPrompt.kind;
    urlPrompt = null;
    if (kind === "image") {
      editor.chain().focus().setImage({ src: url }).run();
    } else if (kind === "card") {
      const html = `<div class="yomi-og-card" data-url="${url.replace(/"/g, "&quot;")}"><a href="${url.replace(/"/g, "&quot;")}" target="_blank" rel="noopener">${url}</a></div>`;
      editor.chain().focus().insertContent(html).run();
    } else {
      editor
        .chain()
        .focus()
        .insertContent({
          type: "text",
          text: url,
          marks: [{ type: "link", attrs: { href: url } }]
        })
        .run();
    }
  }

  function scrollSlashItemIntoView() {
    const target = filteredItems[slashIndex];
    if (target) {
      document.getElementById(`slash-item-${target.id}`)?.scrollIntoView({ block: "nearest" });
    }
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
      const spaceBelow = window.innerHeight - coords.bottom;
      slashAbove = spaceBelow < 320 && coords.top > spaceBelow;
      slashPos = {
        top: slashAbove ? coords.top - rect.top - 6 : coords.bottom - rect.top + 6,
        left: Math.max(0, Math.min(coords.left - rect.left, Math.max(0, rect.width - 336)))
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
        Table.configure({ resizable: true }),
        TableRow,
        TableHeader,
        TableCell,
        TaskList,
        TaskItem.configure({ nested: true }),
        Markdown.configure({ html: true })
      ],
      content: value,
      editorProps: {
        attributes: {
          class:
            "prose-yomi min-h-[28rem] w-full max-w-none cursor-text py-2 focus:outline-none"
        },
        handleDOMEvents: {
          drop: (view, event) => {
            if (!onUploadImage) return false;
            const files = Array.from(event.dataTransfer?.files ?? []);
            if (files.length === 0) return false;
            event.preventDefault();
            dragActive = false;
            const pos =
              view.posAtCoords({ left: event.clientX, top: event.clientY })?.pos ??
              view.state.selection.from;
            void uploadDropped(event, pos);
            return true;
          }
        },
        handleKeyDown: (_view, event) => {
          if (!slashOpen || filteredItems.length === 0) return false;
          if (event.key === "ArrowDown") {
            event.preventDefault();
            slashIndex = (slashIndex + 1) % filteredItems.length;
            scrollSlashItemIntoView();
            return true;
          }
          if (event.key === "ArrowUp") {
            event.preventDefault();
            slashIndex = (slashIndex - 1 + filteredItems.length) % filteredItems.length;
            scrollSlashItemIntoView();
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
        toolbarTick += 1;
      },
      onSelectionUpdate: ({ editor: instance }) => {
        updateSlashMenu(instance);
        toolbarTick += 1;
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

  function isActive(name: string, attrs?: Record<string, unknown>): boolean {
    void toolbarTick;
    return editor?.isActive(name, attrs) ?? false;
  }

  function run(command: (ed: Editor) => void) {
    if (!editor) return;
    command(editor);
  }

  function tbBtn(active: boolean): string {
    return cn(
      "flex size-6 items-center justify-center rounded text-muted-foreground transition-colors hover:bg-accent hover:text-accent-foreground",
      active && "bg-accent text-accent-foreground"
    );
  }

  const CODE_LANGUAGES = [
    "", "bash", "c", "cpp", "csharp", "css", "diff", "dockerfile", "go", "graphql",
    "html", "java", "javascript", "json", "kotlin", "markdown", "nginx", "php",
    "plaintext", "python", "ruby", "rust", "scss", "shell", "sql", "svelte",
    "swift", "toml", "typescript", "xml", "yaml"
  ];

  function currentCodeLanguage(): string {
    void toolbarTick;
    return (editor?.getAttributes("codeBlock").language as string | undefined) ?? "";
  }

  function setCodeLanguage(event: Event) {
    const value = (event.currentTarget as HTMLSelectElement).value;
    if (!editor) return;
    editor.chain().focus().updateAttributes("codeBlock", { language: value || null }).run();
  }
</script>

<div
  bind:this={container}
  class="relative min-h-[28rem] w-full"
  role="region"
  aria-label={i18n.t("editor.bodyPlaceholder")}
  ondragover={handleDragOver}
  ondragleave={handleDragLeave}
  ondrop={(event) => {
    if (!onUploadImage || !hasFiles(event)) return;
    const handled = event.defaultPrevented;
    event.preventDefault();
    dragActive = false;
    if (!handled && editor) {
      const pos =
        editor.view.posAtCoords({ left: event.clientX, top: event.clientY })?.pos ??
        editor.state.selection.from;
      void uploadDropped(event, pos);
    }
  }}
>
  <div
    class="sticky top-0 z-30 mb-2 flex flex-wrap items-center gap-0.5 rounded-md border border-border bg-background/95 px-1 py-1 backdrop-blur-sm"
    role="toolbar"
    aria-label={i18n.t("editor.toolbar")}
  >
    <button type="button" class={tbBtn(isActive("bold"))} title={i18n.t("editor.bold")} aria-label={i18n.t("editor.bold")}
      onmousedown={(e) => { e.preventDefault(); run((ed) => ed.chain().focus().toggleBold().run()); }}>
      <BoldIcon class="size-3.5" />
    </button>
    <button type="button" class={tbBtn(isActive("italic"))} title={i18n.t("editor.italic")} aria-label={i18n.t("editor.italic")}
      onmousedown={(e) => { e.preventDefault(); run((ed) => ed.chain().focus().toggleItalic().run()); }}>
      <ItalicIcon class="size-3.5" />
    </button>
    <button type="button" class={tbBtn(isActive("strike"))} title={i18n.t("editor.strike")} aria-label={i18n.t("editor.strike")}
      onmousedown={(e) => { e.preventDefault(); run((ed) => ed.chain().focus().toggleStrike().run()); }}>
      <StrikethroughIcon class="size-3.5" />
    </button>
    <button type="button" class={tbBtn(isActive("underline"))} title={i18n.t("editor.underline")} aria-label={i18n.t("editor.underline")}
      onmousedown={(e) => { e.preventDefault(); run((ed) => ed.chain().focus().toggleUnderline().run()); }}>
      <UnderlineIcon class="size-3.5" />
    </button>
    <button type="button" class={tbBtn(isActive("code"))} title={i18n.t("editor.inlineCode")} aria-label={i18n.t("editor.inlineCode")}
      onmousedown={(e) => { e.preventDefault(); run((ed) => ed.chain().focus().toggleCode().run()); }}>
      <InlineCodeIcon class="size-3.5" />
    </button>
    <span class="mx-1 h-4 w-px bg-border"></span>
    <button type="button" class={tbBtn(isActive("heading", { level: 1 }))} title="H1"
      onmousedown={(e) => { e.preventDefault(); run((ed) => ed.chain().focus().toggleHeading({ level: 1 }).run()); }}>
      <Heading1Icon class="size-3.5" />
    </button>
    <button type="button" class={tbBtn(isActive("heading", { level: 2 }))} title="H2"
      onmousedown={(e) => { e.preventDefault(); run((ed) => ed.chain().focus().toggleHeading({ level: 2 }).run()); }}>
      <Heading2Icon class="size-3.5" />
    </button>
    <button type="button" class={tbBtn(isActive("heading", { level: 3 }))} title="H3"
      onmousedown={(e) => { e.preventDefault(); run((ed) => ed.chain().focus().toggleHeading({ level: 3 }).run()); }}>
      <Heading3Icon class="size-3.5" />
    </button>
    <span class="mx-1 h-4 w-px bg-border"></span>
    <button type="button" class={tbBtn(isActive("bulletList"))} title={i18n.t("block.bulletList.label")}
      onmousedown={(e) => { e.preventDefault(); run((ed) => ed.chain().focus().toggleBulletList().run()); }}>
      <ListIcon class="size-3.5" />
    </button>
    <button type="button" class={tbBtn(isActive("orderedList"))} title={i18n.t("block.orderedList.label")}
      onmousedown={(e) => { e.preventDefault(); run((ed) => ed.chain().focus().toggleOrderedList().run()); }}>
      <ListOrderedIcon class="size-3.5" />
    </button>
    <button type="button" class={tbBtn(isActive("taskList"))} title={i18n.t("block.taskList.label")}
      onmousedown={(e) => { e.preventDefault(); run((ed) => ed.chain().focus().toggleTaskList().run()); }}>
      <ListChecksIcon class="size-3.5" />
    </button>
    <button type="button" class={tbBtn(isActive("blockquote"))} title={i18n.t("block.blockquote.label")}
      onmousedown={(e) => { e.preventDefault(); run((ed) => ed.chain().focus().toggleBlockquote().run()); }}>
      <QuoteIcon class="size-3.5" />
    </button>
    <button type="button" class={tbBtn(isActive("codeBlock"))} title={i18n.t("block.codeBlock.label")}
      onmousedown={(e) => { e.preventDefault(); run((ed) => ed.chain().focus().toggleCodeBlock().run()); }}>
      <CodeIcon class="size-3.5" />
    </button>
    {#if isActive("codeBlock")}
      <select
        class="ml-0.5 h-6 rounded border border-input bg-transparent px-1 text-[11px] text-foreground outline-none focus:border-ring"
        value={currentCodeLanguage()}
        aria-label={i18n.t("editor.codeLanguage")}
        title={i18n.t("editor.codeLanguage")}
        onchange={setCodeLanguage}
      >
        {#each CODE_LANGUAGES as lang (lang)}
          <option value={lang}>{lang || i18n.t("editor.codeLanguageAuto")}</option>
        {/each}
      </select>
    {/if}
    <button type="button" class={tbBtn(isActive("table"))} title={i18n.t("block.table.label")}
      onmousedown={(e) => { e.preventDefault(); run((ed) => ed.chain().focus().insertTable({ rows: 3, cols: 3, withHeaderRow: true }).run()); }}>
      <TableIcon class="size-3.5" />
    </button>
    <button type="button" class={tbBtn(false)} title={i18n.t("block.linkCard.label")}
      onmousedown={(e) => { e.preventDefault(); void openUrlPrompt("card"); }}>
      <ExternalLinkIcon class="size-3.5" />
    </button>
    <span class="mx-1 h-4 w-px bg-border"></span>
    <button type="button" class={tbBtn(false)} title={i18n.t("editor.undo")} aria-label={i18n.t("editor.undo")}
      onmousedown={(e) => { e.preventDefault(); run((ed) => ed.chain().focus().undo().run()); }}>
      <Undo2Icon class="size-3.5" />
    </button>
    <button type="button" class={tbBtn(false)} title={i18n.t("editor.redo")} aria-label={i18n.t("editor.redo")}
      onmousedown={(e) => { e.preventDefault(); run((ed) => ed.chain().focus().redo().run()); }}>
      <Redo2Icon class="size-3.5" />
    </button>
  </div>

  {#if isActive("table")}
    <div class="mb-2 flex flex-wrap items-center gap-1 rounded-md border border-border bg-muted/40 px-1.5 py-1 text-[11px]">
      <button type="button" class="rounded px-1.5 py-0.5 hover:bg-accent" onmousedown={(e) => { e.preventDefault(); run((ed) => ed.chain().focus().addColumnBefore().run()); }}>{i18n.t("table.addColumnBefore")}</button>
      <button type="button" class="rounded px-1.5 py-0.5 hover:bg-accent" onmousedown={(e) => { e.preventDefault(); run((ed) => ed.chain().focus().addColumnAfter().run()); }}>{i18n.t("table.addColumnAfter")}</button>
      <button type="button" class="rounded px-1.5 py-0.5 hover:bg-accent" onmousedown={(e) => { e.preventDefault(); run((ed) => ed.chain().focus().deleteColumn().run()); }}>{i18n.t("table.deleteColumn")}</button>
      <button type="button" class="rounded px-1.5 py-0.5 hover:bg-accent" onmousedown={(e) => { e.preventDefault(); run((ed) => ed.chain().focus().addRowBefore().run()); }}>{i18n.t("table.addRowBefore")}</button>
      <button type="button" class="rounded px-1.5 py-0.5 hover:bg-accent" onmousedown={(e) => { e.preventDefault(); run((ed) => ed.chain().focus().addRowAfter().run()); }}>{i18n.t("table.addRowAfter")}</button>
      <button type="button" class="rounded px-1.5 py-0.5 hover:bg-accent" onmousedown={(e) => { e.preventDefault(); run((ed) => ed.chain().focus().deleteRow().run()); }}>{i18n.t("table.deleteRow")}</button>
      <button type="button" class="rounded px-1.5 py-0.5 text-destructive hover:bg-accent" onmousedown={(e) => { e.preventDefault(); run((ed) => ed.chain().focus().deleteTable().run()); }}>{i18n.t("table.delete")}</button>
    </div>
  {/if}

  {#if !value.trim()}
    <p class="pointer-events-none absolute top-10 left-0 text-sm text-muted-foreground/70">
      {i18n.t("editor.bodyPlaceholder")}
    </p>
  {/if}

  <div bind:this={element} class="min-h-[28rem] w-full"></div>

  {#if dragActive || uploading}
    <div
      class="pointer-events-none absolute inset-0 z-40 flex items-center justify-center rounded-lg border-2 border-dashed border-ring bg-background/80 px-4 text-center text-sm text-foreground backdrop-blur-sm"
    >
      {uploading ? i18n.t("editor.uploadingImage") : i18n.t("editor.dropImage")}
    </div>
  {/if}

  {#if urlPrompt}
    <form
      bind:this={urlForm}
      class="absolute z-50 flex w-80 items-center gap-1.5 rounded-lg border border-border bg-popover p-2 text-popover-foreground shadow-lg"
      style="top: {slashPos.top}px; left: {slashPos.left}px;{slashAbove ? ' transform: translateY(-100%);' : ''}"
      onsubmit={submitUrlPrompt}
      onfocusout={(event) => {
        const next = event.relatedTarget as Node | null;
        if (!next || !urlForm?.contains(next)) closeUrlPrompt();
      }}
    >
      <input
        bind:this={urlInput}
        bind:value={urlPrompt.value}
        type="text"
        inputmode="url"
        autocapitalize="none"
        autocorrect="off"
        autocomplete="off"
        spellcheck={false}
        class="h-7 min-w-0 flex-1 rounded-md border border-input bg-transparent px-2 text-xs text-foreground outline-none placeholder:text-muted-foreground focus:border-ring"
        placeholder={urlPrompt.kind === "image" ? i18n.t("editor.urlImage") : urlPrompt.kind === "card" ? i18n.t("editor.urlCard") : i18n.t("editor.urlLink")}
        aria-label={urlPrompt.kind === "image" ? i18n.t("editor.urlImage") : urlPrompt.kind === "card" ? i18n.t("editor.urlCard") : i18n.t("editor.urlLink")}
        onkeydown={(event) => {
          if (event.key === "Escape") {
            event.preventDefault();
            cancelUrlPrompt();
          }
        }}
      />
      <Button type="submit" size="xs" disabled={!urlPrompt.value.trim()}>{i18n.t("editor.insert")}</Button>
      <Button type="button" variant="ghost" size="xs" onclick={cancelUrlPrompt}>{i18n.t("editor.cancel")}</Button>
    </form>
  {/if}

  {#if slashOpen && filteredItems.length > 0}
    <div
      class="absolute z-50 max-h-72 w-64 overflow-y-auto rounded-lg border border-border bg-popover p-1 text-popover-foreground shadow-lg"
      style="top: {slashPos.top}px; left: {slashPos.left}px;{slashAbove ? ' transform: translateY(-100%);' : ''}"
      role="listbox"
      aria-label={i18n.t("editor.insertBlock")}
    >
      {#each filteredItems as item, idx (item.id)}
        <button
          id={`slash-item-${item.id}`}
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
            <span class="truncate text-xs font-medium">{i18n.t(`block.${item.id}.label`)}</span>
            <span class="truncate text-[11px] text-muted-foreground">{i18n.t(`block.${item.id}.description`)}</span>
          </div>
        </button>
      {/each}
    </div>
  {/if}
</div>
