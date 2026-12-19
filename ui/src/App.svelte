<script lang="ts">
  import { activeRace, appInfo, toCommandError } from "./lib/api";
  import Finder from "./lib/Finder.svelte";
  import History from "./lib/History.svelte";
  import Room from "./lib/Room.svelte";
  import Start from "./lib/Start.svelte";
  import Stats from "./lib/Stats.svelte";

  const tabs = [
    ["start", "Race"],
    ["history", "History"],
    ["stats", "Statistics"],
  ] as const;

  let view = $state<"start" | "search" | "history" | "stats">("start");
  /** The open race covers whatever view you came from. */
  let race = $state<string>();
  // The search is only created, and only then loads anything, once asked for.
  let searchOpened = $state(false);
  let finder = $state<Finder>();

  const open = (name: string) => (race = name);

  let version = $state("");
  let startupError = $state("");
  let ready = $state(false);

  async function start() {
    try {
      const info = await appInfo();
      version = info.version;
      if (info.startupError) throw info.startupError;
      // After a restart, go straight back to the race you were in.
      race = (await activeRace()) ?? undefined;
      ready = true;
    } catch (e) {
      startupError = toCommandError(e).message;
    }
  }
  start();
</script>

<main>
  <header>
    <h1>Racetime Async</h1>
    {#if ready && !race}
      <nav>
        {#each tabs as [target, label] (target)}
          <button
            class="tab"
            aria-current={view === target || (view === "search" && target === "start")
              ? "page"
              : undefined}
            onclick={() => (view = target)}
          >
            {label}
          </button>
        {/each}
      </nav>
    {/if}
  </header>

  {#if startupError}
    <section role="alert">
      <h2>Racetime Async could not open your data</h2>
      <p>Reason: {startupError}.</p>
      <p>Nothing was deleted. Close the app and try again once this is solved.</p>
    </section>
  {:else if !ready}
    <!-- Only for a moment. -->
  {:else if race}
    <Room
      name={race}
      onleave={() => (race = undefined)}
      ondone={(name, done) => finder?.markDone(name, done)}
    />
  {:else if view === "start"}
    <Start
      onopen={open}
      onsearch={() => {
        searchOpened = true;
        view = "search";
      }}
    />
  {:else if view === "history"}
    <History onopen={open} />
  {:else if view === "stats"}
    <Stats />
  {/if}
  {#if searchOpened}
    <!-- Kept alive so a search is still there when you come back. -->
    <div class="view" hidden={race !== undefined || view !== "search"}>
      <div><button onclick={() => (view = "start")}>Back</button></div>
      <Finder bind:this={finder} onopen={open} />
    </div>
  {/if}
</main>
<footer class="muted">
  {#if version}Version {version}{/if}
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

  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem 1.5rem;
    min-height: 2.4rem;
  }

  nav {
    display: flex;
    gap: 0.25rem;
  }

  .tab {
    border-color: transparent;
    background: none;
    color: var(--muted);
  }

  .tab[aria-current] {
    background: var(--raised);
    color: var(--text);
  }

  h1 {
    font-size: 1.25rem;
  }

  section {
    display: grid;
    gap: 0.75rem;
    padding: 1.5rem;
    border: 1px solid var(--bad);
    border-radius: 8px;
  }

  footer {
    padding: 0 1.5rem 1.5rem;
    text-align: center;
    font-size: 0.85rem;
  }
</style>
