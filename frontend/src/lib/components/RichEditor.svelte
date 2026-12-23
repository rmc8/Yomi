<script lang="ts">
  import { onDestroy, onMount, tick } from "svelte";
  import { Editor } from "@tiptap/core";
  import StarterKit from "@tiptap/starter-kit";
  import Image from "@tiptap/extension-image";
  import Link from "@tiptap/extension-link";
  import { Table, TableCell, TableHeader, TableRow } from "@tiptap/extension-table";
  import { TaskItem, TaskList } from "@tiptap/extension-list";
  import { Markdown } from "tiptap-markdown";
  import { i18n } from "#lib/i18n.svelte";
  import * as InputGroup from "#lib/components/ui/input-group";
  import * as NativeSelect from "#lib/components/ui/native-select";
  import ImageIcon from "@lucide/svelte/icons/image";
  import RichEditorSlashMenu from "#lib/components/RichEditorSlashMenu.svelte";
  import RichEditorTableToolbar from "#lib/components/RichEditorTableToolbar.svelte";
  import {
    CODE_LANGUAGES,
    createSlashItems,
    filterSlashItems,
    getEditorMarkdown,
    insertUrlPromptContent,
    normalizeUrl,
    type SlashItem,
    type UrlPromptKind
  } from "#lib/rich-editor";

  interface Props {
    value: string;
    onChange: (next: string) => void;
    onUploadImage?: (file: File) => Promise<string>;
  }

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
  let toolbarTick = $state(0);
  let urlPrompt = $state<{ kind: UrlPromptKind; value: string } | null>(null);
  let urlInput = $state<HTMLInputElement | null>(null);
  let urlForm = $state<HTMLFormElement | null>(null);
  const SLASH_ITEMS = createSlashItems((kind) => void openUrlPrompt(kind));

  const filteredItems = $derived(filterSlashItems(SLASH_ITEMS, slashQuery));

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

  function submitUrlPrompt(event: SubmitEvent) {
    event.preventDefault();
    if (!editor || !urlPrompt) return;
    const url = normalizeUrl(urlPrompt.value, urlPrompt.kind === "link" || urlPrompt.kind === "card");
    if (!url) return;
    const kind = urlPrompt.kind;
    urlPrompt = null;
    insertUrlPromptContent(editor, kind, url);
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
        const md = getEditorMarkdown(instance);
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
  {#if isActive("codeBlock")}
    <div class="mb-2 flex items-center gap-2 text-xs text-muted-foreground">
      <label for="rich-editor-code-lang">{i18n.t("editor.codeLanguage")}</label>
      <NativeSelect.Root
        class="[&_select]:h-6 [&_select]:pl-1.5 [&_select]:pr-7 [&_select]:text-[11px]"
        value={currentCodeLanguage()}
        onchange={setCodeLanguage}
      >
        {#each CODE_LANGUAGES as lang (lang)}
          <NativeSelect.Option value={lang}>
            {lang || i18n.t("editor.codeLanguageAuto")}
          </NativeSelect.Option>
        {/each}
      </NativeSelect.Root>
    </div>
  {/if}

  {#if isActive("table")}
    <RichEditorTableToolbar onRun={run} />
  {/if}

  {#if !value.trim()}
    <div class="pointer-events-none absolute inset-x-0 top-0 flex flex-col items-start gap-3 pt-1">
      <p class="font-editorial text-2xl leading-tight text-foreground/30 md:text-[1.75rem]">
        {i18n.t("editor.emptyTitle")}
      </p>
      <div class="flex flex-wrap items-center gap-x-5 gap-y-2 text-xs text-muted-foreground/90">
        <span class="inline-flex items-center gap-1.5">
          <kbd class="inline-flex h-5 min-w-5 items-center justify-center rounded border border-border bg-background px-1.5 font-mono text-[11px] text-foreground shadow-[0_1px_0_var(--border)]">/</kbd>
          {i18n.t("editor.hintSlash")}
        </span>
        <span class="inline-flex items-center gap-1.5">
          <ImageIcon class="size-3.5" />
          {i18n.t("editor.hintDrop")}
        </span>
      </div>
    </div>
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
      class="absolute z-50 w-80 rounded-lg text-popover-foreground"
      style="top: {slashPos.top}px; left: {slashPos.left}px;{slashAbove ? ' transform: translateY(-100%);' : ''}"
      onsubmit={submitUrlPrompt}
      onfocusout={(event) => {
        const next = event.relatedTarget as Node | null;
        if (!next || !urlForm?.contains(next)) closeUrlPrompt();
      }}
    >
      <InputGroup.Root class="h-8 bg-popover shadow-lg">
        <InputGroup.Input
          bind:ref={urlInput}
          bind:value={urlPrompt.value}
          type="text"
          inputmode="url"
          autocapitalize="none"
          autocorrect="off"
          autocomplete="off"
          spellcheck={false}
          class="h-8 min-w-0 text-xs"
          placeholder={urlPrompt.kind === "image" ? i18n.t("editor.urlImage") : urlPrompt.kind === "card" ? i18n.t("editor.urlCard") : i18n.t("editor.urlLink")}
          aria-label={urlPrompt.kind === "image" ? i18n.t("editor.urlImage") : urlPrompt.kind === "card" ? i18n.t("editor.urlCard") : i18n.t("editor.urlLink")}
          onkeydown={(event) => {
            if (event.key === "Escape") {
              event.preventDefault();
              cancelUrlPrompt();
            }
          }}
        />
        <InputGroup.Addon align="inline-end" class="gap-1 pr-1">
          <InputGroup.Button
            type="submit"
            variant="default"
            size="xs"
            disabled={!urlPrompt.value.trim()}
          >
            {i18n.t("editor.insert")}
          </InputGroup.Button>
          <InputGroup.Button
            type="button"
            variant="ghost"
            size="xs"
            onclick={cancelUrlPrompt}
          >
            {i18n.t("editor.cancel")}
          </InputGroup.Button>
        </InputGroup.Addon>
      </InputGroup.Root>
    </form>
  {/if}

  {#if slashOpen && filteredItems.length > 0}
    <RichEditorSlashMenu
      items={filteredItems}
      index={slashIndex}
      top={slashPos.top}
      left={slashPos.left}
      above={slashAbove}
      onSelect={applySlashItem}
    />
  {/if}
</div>
