<script lang="ts">
  import { activeRace, appInfo } from "./lib/api";
  import Finder from "./lib/Finder.svelte";
  import Room from "./lib/Room.svelte";

  let race = $state<string>();
  let finder: Finder;

  // After a restart, go straight back to the race you were in.
  activeRace().then(
    (active) => (race ??= active ?? undefined),
    // Finder still works, and starting a race reports the same problem.
    () => {},
  );
</script>

<main>
  <h1>Racetime Async</h1>
  <!-- Kept alive so a search is still there when you come back. -->
  <div class="view" hidden={race !== undefined}>
    <Finder bind:this={finder} onopen={(name) => (race = name)} />
  </div>
  {#if race}
    <Room name={race} onleave={() => (race = undefined)} ondone={(name) => finder.markDone(name)} />
  {/if}
</main>
<footer class="muted">
  {#await appInfo() then { version }}Version {version}{/await}
</footer>

<style>
  main,
  .view {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 1.25rem;
  }

  main {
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
