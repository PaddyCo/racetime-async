<script lang="ts">
  import { appInfo } from "./lib/api";
  import Finder from "./lib/Finder.svelte";
</script>

<main>
  <h1>Racetime Async</h1>
  <Finder />
</main>
<footer class="muted">
  {#await appInfo() then { version }}Version {version}{/await}
</footer>

<style>
  main {
    display: grid;
    gap: 1.25rem;
    max-width: 62rem;
    margin: 0 auto;
    padding: 1.5rem;
  }

  h1 {
    font-size: 1.25rem;
  }

  footer {
    padding: 0 1.5rem 1.5rem;
    text-align: center;
    font-size: 0.85rem;
  }
</style>
