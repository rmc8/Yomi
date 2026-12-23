<script lang="ts">
  import { onMount } from "svelte";
  import "@fontsource/noto-sans/400.css";
  import "@fontsource/noto-sans/500.css";
  import "../app.css";
  import { themeStore } from "$lib/theme.svelte";

  let { children } = $props();

  onMount(() => {
    themeStore.init();
  });
</script>

{@render children()}
