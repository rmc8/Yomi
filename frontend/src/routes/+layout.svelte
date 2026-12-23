<script lang="ts">
  import { onMount } from "svelte";
  import "@fontsource/noto-sans/400.css";
  import "@fontsource/noto-sans/700.css";
  import "../app.css";
  import { themeStore } from "$lib/theme.svelte";
  import { i18n } from "$lib/i18n.svelte";
  import { setBackendLocale } from "$lib/api";

  let { children } = $props();

  onMount(() => {
    themeStore.init();
    void setBackendLocale(i18n.locale).catch(() => {});
    // Load the large CJK font subsets after first paint to keep the initial CSS render path small.
    void import("@fontsource/noto-sans-jp/400.css");
    void import("@fontsource/noto-sans-jp/700.css");
  });
</script>

{@render children()}
