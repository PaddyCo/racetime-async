<script lang="ts">
  import { appInfo } from "./lib/api";

  const info = appInfo();
</script>

<main>
  <h1>Racetime Async</h1>
  {#await info}
    <p>Loading…</p>
  {:then { version, userAgent }}
    <p>Version {version}</p>
    <p>Identifies to racetime.gg as <code>{userAgent}</code></p>
  {:catch error}
    <p role="alert">Could not reach the backend: {error}</p>
  {/await}
</main>

<style>
  main {
    padding: 2rem;
  }
</style>
