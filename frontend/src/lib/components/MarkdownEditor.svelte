<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { Compartment, EditorState } from "@codemirror/state";
  import { EditorView, placeholder as cmPlaceholder } from "@codemirror/view";
  import { basicSetup } from "codemirror";
  import { markdown } from "@codemirror/lang-markdown";
  import { i18n } from "$lib/i18n.svelte";

  let {
    value = $bindable(""),
    placeholder = undefined,
    onUploadImage
  }: {
    value?: string;
    placeholder?: string;
    onUploadImage?: (file: File) => Promise<string>;
  } = $props();

  let container: HTMLDivElement | undefined = $state();
  let view: EditorView | undefined;
  let internalUpdate = false;
  let dragActive = $state(false);
  let uploading = $state(false);
  const placeholderCompartment = new Compartment();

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
    if (!next || !container?.parentElement?.contains(next)) {
      dragActive = false;
    }
  }

  async function uploadDropped(event: DragEvent, targetView: EditorView) {
    if (!onUploadImage) return;
    const all = Array.from(event.dataTransfer?.files ?? []);
    if (all.length === 0) return;
    dragActive = false;
    const files = all.filter((file) => file.type.startsWith("image/"));
    const queue = files.length > 0 ? files : all.slice(0, 1);
    const coords = targetView.posAtCoords({ x: event.clientX, y: event.clientY });
    let pos = coords ?? targetView.state.selection.main.head;
    uploading = true;
    try {
      for (const file of queue) {
        const url = await onUploadImage(file);
        const alt =
          file.name.replace(/\.[^.]+$/, "").replace(/[\[\]]/g, "").trim() || "image";
        const doc = targetView.state.doc;
        const before = pos > 0 ? doc.sliceString(pos - 1, pos) : "";
        const after = pos < doc.length ? doc.sliceString(pos, pos + 1) : "";
        const prefix = before && before !== "\n" ? "\n\n" : "";
        const suffix = after && after !== "\n" ? "\n\n" : prefix ? "\n" : "";
        const insert = `${prefix}![${alt}](${url})${suffix}`;
        targetView.dispatch({
          changes: { from: pos, insert },
          selection: { anchor: pos + insert.length }
        });
        pos += insert.length;
      }
      targetView.focus();
    } catch {
      // The write page reports the upload failure in the shared status line.
    } finally {
      uploading = false;
    }
  }

  onMount(() => {
    if (!container) return;
    const state = EditorState.create({
      doc: value,
      extensions: [
        basicSetup,
        markdown(),
        EditorView.lineWrapping,
        EditorView.domEventHandlers({
          drop(event, targetView) {
            if (!onUploadImage) return false;
            const files = Array.from(event.dataTransfer?.files ?? []);
            if (files.length === 0) return false;
            event.preventDefault();
            void uploadDropped(event, targetView);
            return true;
          }
        }),
        placeholderCompartment.of(cmPlaceholder(placeholder ?? i18n.t("editor.markdownPlaceholder"))),
        EditorView.updateListener.of((update) => {
          if (update.docChanged) {
            internalUpdate = true;
            value = update.state.doc.toString();
            internalUpdate = false;
          }
        }),
        EditorView.theme({
          "&": {
            height: "100%",
            fontSize: "15px",
            backgroundColor: "transparent"
          },
          ".cm-scroller": {
            fontFamily:
              'ui-monospace, SFMono-Regular, Menlo, "Hiragino Sans", sans-serif',
            lineHeight: "1.8"
          },
          ".cm-content": {
            padding: "16px 0",
            caretColor: "var(--foreground)"
          },
          ".cm-gutters": {
            backgroundColor: "transparent",
            border: "none",
            color: "var(--muted-foreground)"
          },
          "&.cm-focused": {
            outline: "none"
          },
          ".cm-activeLine": {
            backgroundColor: "color-mix(in oklch, var(--foreground) 5%, transparent)"
          },
          ".cm-activeLineGutter": {
            backgroundColor: "transparent",
            color: "var(--foreground)"
          },
          "&.cm-focused .cm-selectionBackground, .cm-selectionBackground": {
            backgroundColor: "color-mix(in oklch, var(--foreground) 14%, transparent)"
          },
          ".cm-selectionMatch": {
            backgroundColor: "color-mix(in oklch, var(--foreground) 10%, transparent)"
          },
          ".cm-cursor, .cm-dropCursor": {
            borderLeftColor: "var(--foreground)"
          },
          ".cm-placeholder": {
            color: "var(--muted-foreground)"
          }
        })
      ]
    });

    view = new EditorView({ state, parent: container });
  });

  $effect(() => {
    if (!view || internalUpdate) return;
    const current = view.state.doc.toString();
    if (value !== current) {
      view.dispatch({
        changes: { from: 0, to: current.length, insert: value }
      });
    }
  });

  $effect(() => {
    const next = placeholder ?? i18n.t("editor.markdownPlaceholder");
    if (view) {
      view.dispatch({
        effects: placeholderCompartment.reconfigure(cmPlaceholder(next))
      });
    }
  });

  onDestroy(() => {
    view?.destroy();
  });
</script>

<div
  class="relative h-full min-h-[420px] w-full"
  role="region"
  aria-label={i18n.t("editor.markdownPlaceholder")}
  ondragover={handleDragOver}
  ondragleave={handleDragLeave}
  ondrop={(event) => {
    if (onUploadImage && hasFiles(event)) {
      event.preventDefault();
      dragActive = false;
    }
  }}
>
  <div bind:this={container} class="h-full w-full"></div>
  {#if dragActive || uploading}
    <div
      class="pointer-events-none absolute inset-0 z-40 flex items-center justify-center rounded-lg border-2 border-dashed border-ring bg-background/80 px-4 text-center text-sm text-foreground backdrop-blur-sm"
    >
      {uploading ? i18n.t("editor.uploadingImage") : i18n.t("editor.dropImage")}
    </div>
  {/if}
</div>
