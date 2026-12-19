<script lang="ts">
  import { activeRace, appInfo } from "./lib/api";
  import Finder from "./lib/Finder.svelte";
  import Room from "./lib/Room.svelte";
  import Start from "./lib/Start.svelte";

  let race = $state<string>();
  let view = $state<"start" | "search">("start");
  // The search is only created, and only then loads anything, once asked for.
  let searchOpened = $state(false);
  let finder = $state<Finder>();

  const open = (name: string) => (race = name);

  // After a restart, go straight back to the race you were in.
  activeRace().then(
    (active) => (race ??= active ?? undefined),
    // Finder still works, and starting a race reports the same problem.
    () => {},
  );
</script>

<main>
  <h1>Racetime Async</h1>
  {#if !race && view === "start"}
    <Start
      onopen={open}
      onsearch={() => {
        searchOpened = true;
        view = "search";
      }}
    />
  {/if}
  {#if searchOpened}
    <!-- Kept alive so a search is still there when you come back. -->
    <div class="view" hidden={race !== undefined || view !== "search"}>
      <div><button onclick={() => (view = "start")}>Back</button></div>
      <Finder bind:this={finder} onopen={open} />
    </div>
  {/if}
  {#if race}
    <Room
      name={race}
      onleave={() => (race = undefined)}
      ondone={(name) => finder?.markDone(name)}
    />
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
