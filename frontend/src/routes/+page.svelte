<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";

  let message = $state("");

  async function testGreet() {
    message = await invoke<string>("greet", { name: "Standard.site" });
  }
</script>

<main class="container">
  <h1>Yomi</h1>
  <p>Standard.site viewer &amp; editor</p>

  <button onclick={testGreet}>Check backend</button>
  {#if message}
    <p class="result">{message}</p>
  {/if}
</main>

<style>
  :global(body) {
    margin: 0;
    font-family: system-ui, -apple-system, sans-serif;
    background: #fafafa;
    color: #18181b;
  }

  .container {
    max-width: 720px;
    margin: 0 auto;
    padding: 4rem 1.5rem;
  }

  h1 {
    font-size: 2rem;
    margin: 0 0 0.5rem;
  }

  p {
    color: #52525b;
    margin: 0 0 1.5rem;
  }

  button {
    padding: 0.5rem 1rem;
    font-size: 0.95rem;
    border: 1px solid #d4d4d8;
    border-radius: 6px;
    background: #ffffff;
    cursor: pointer;
  }

  button:hover {
    background: #f4f4f5;
  }

  .result {
    margin-top: 1rem;
    color: #18181b;
  }
</style>
