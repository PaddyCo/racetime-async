<script lang="ts">
  import { searchRacers, toCommandError } from "./api";
  import type { CommandError } from "./bindings/CommandError";
  import type { Racer } from "./bindings/Racer";
  import ErrorNotice from "./ErrorNotice.svelte";

  let { racer = $bindable() }: { racer: Racer | undefined } = $props();

  let term = $state("");
  let found = $state.raw<Racer[]>();
  let busy = $state(false);
  let error = $state.raw<CommandError>();

  // Only on submit, never per keystroke: every search is a request.
  async function search() {
    if (!term.trim() || busy) return;
    busy = true;
    error = undefined;
    try {
      found = await searchRacers(term);
    } catch (e) {
      error = toCommandError(e);
    } finally {
      busy = false;
    }
  }

  function pick(choice: Racer) {
    racer = choice;
    found = undefined;
    term = "";
  }
</script>

{#if racer}
  <div class="row">
    <span>Racer: <strong>{racer.name}</strong></span>
    <button onclick={() => (racer = undefined)}>Clear racer</button>
  </div>
{:else}
  <form
    class="row"
    onsubmit={(event) => {
      event.preventDefault();
      search();
    }}
  >
    <label>
      Racer
      <input placeholder="Anyone" bind:value={term} />
    </label>
    <button disabled={busy || !term.trim()}>{busy ? "Searching…" : "Look up"}</button>
  </form>
  {#if error}
    <ErrorNotice {error} retry={search} />
  {:else if found?.length === 0}
    <p class="muted">No racer found.</p>
  {:else if found}
    <div class="row">
      {#each found as choice (choice.id)}
        <button onclick={() => pick(choice)}>{choice.name}</button>
      {/each}
    </div>
  {/if}
{/if}

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: 0.5rem;
  }

  div.row {
    align-items: center;
  }

  label {
    display: grid;
    gap: 0.3rem;
  }
</style>
