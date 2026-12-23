<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { EditorState } from "@codemirror/state";
  import { EditorView, placeholder as cmPlaceholder } from "@codemirror/view";
  import { basicSetup } from "codemirror";
  import { markdown } from "@codemirror/lang-markdown";

  let {
    value = $bindable(""),
    placeholder = "Markdown で本文を書く..."
  }: {
    value?: string;
    placeholder?: string;
  } = $props();

  let container: HTMLDivElement | undefined = $state();
  let view: EditorView | undefined;
  let internalUpdate = false;

  onMount(() => {
    if (!container) return;
    const state = EditorState.create({
      doc: value,
      extensions: [
        basicSetup,
        markdown(),
        EditorView.lineWrapping,
        cmPlaceholder(placeholder),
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
            padding: "16px 0"
          },
          ".cm-gutters": {
            backgroundColor: "transparent",
            border: "none",
            color: "var(--muted-foreground)"
          },
          "&.cm-focused": {
            outline: "none"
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

  onDestroy(() => {
    view?.destroy();
  });
</script>

<div bind:this={container} class="h-full w-full"></div>
