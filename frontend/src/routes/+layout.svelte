<script lang="ts">
  import "@fontsource/noto-sans/400.css";
  import "@fontsource/noto-sans/500.css";
  import "@fontsource/noto-sans/700.css";
  import "@fontsource/noto-sans-jp/400.css";
  import "@fontsource/noto-sans-jp/500.css";
  import "@fontsource/noto-sans-jp/700.css";
  import "../app.css";

  let { children } = $props();
</script>

{@render children()}
