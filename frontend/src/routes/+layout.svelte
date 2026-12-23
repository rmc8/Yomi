<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { setLucideProps } from "@lucide/svelte/context";
  import "@fontsource/noto-sans/400.css";
  import "@fontsource/noto-sans/500.css";
  import "@fontsource/noto-sans/700.css";
  import "../app.css";
  import { themeStore } from "#lib/theme.svelte";
  import { i18n } from "#lib/i18n.svelte";
  import { setBackendLocale } from "#lib/api";
  import { startBackgroundLoop } from "#lib/background.svelte";

  let { children } = $props();
  let stopBackground: (() => void) | null = null;

  setLucideProps({ strokeWidth: 1.5 });

  onMount(() => {
    themeStore.init();
    void setBackendLocale(i18n.locale).catch(() => {});
    // Load the large CJK font subsets after first paint to keep the initial CSS render path small.
    void import("@fontsource/noto-sans-jp/400.css");
    void import("@fontsource/noto-sans-jp/500.css");
    void import("@fontsource/noto-sans-jp/700.css");
    stopBackground = startBackgroundLoop();
  });

  onDestroy(() => {
    stopBackground?.();
  });
</script>

{@render children()}
