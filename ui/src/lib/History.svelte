<script lang="ts">
  import { history, toCommandError } from "./api";
  import type { CommandError } from "./bindings/CommandError";
  import type { HistoryEntry } from "./bindings/HistoryEntry";
  import ErrorNotice from "./ErrorNotice.svelte";
  import { formatAge, formatTime, ordinal } from "./format";

  let { onopen }: { onopen: (race: string) => void } = $props();

  let entries = $state.raw<HistoryEntry[]>();
  let error = $state.raw<CommandError>();

  async function load() {
    error = undefined;
    try {
      entries = await history();
    } catch (e) {
      error = toCommandError(e);
    }
  }
  load();
</script>

<h2>History</h2>
{#if error}
  <ErrorNotice {error} retry={load} />
{:else if entries?.length === 0}
  <p class="muted">No races yet. Finish one and it shows up here.</p>
{:else if entries}
  <ul>
    {#each entries as entry (entry.name)}
      <li>
        <div class="place">
          {#if entry.place}
            <strong>{ordinal(entry.place)}</strong>
          {:else}
            <strong class="out">DNF</strong>
          {/if}
          <span class="muted">of {entry.fieldSize}</span>
        </div>
        <div class="race">
          <h3>{entry.goal}</h3>
          <p class="muted">
            {entry.category} · {entry.name.split("/")[1]} ·
            <time
              datetime={new Date(entry.doneAt).toISOString()}
              title={new Date(entry.doneAt).toLocaleString()}
            >
              {formatAge(entry.doneAt)}
            </time>
            {#if entry.entered}· time typed in{/if}
          </p>
          {#if entry.notes}<p class="notes">{entry.notes}</p>{/if}
        </div>
        <span class="time">{entry.timeMs === null ? "" : formatTime(entry.timeMs)}</span>
        <button onclick={() => onopen(entry.name)} aria-label="Open {entry.name}">Open</button>
      </li>
    {/each}
  </ul>
{/if}

<style>
  ul {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 0.5rem;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    gap: 1rem;
    padding: 0.75rem 1rem;
    background: var(--surface);
    border-radius: 8px;
  }

  h3 {
    font-size: 1rem;
  }

  .place {
    display: grid;
    flex: 0 0 3.5rem;
    line-height: 1.25;
  }

  .place strong {
    font-size: 1.2rem;
  }

  .out {
    color: var(--bad);
  }

  .race {
    flex: 1;
    min-width: 0;
  }

  .notes {
    display: -webkit-box;
    overflow: hidden;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }

  .time {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  button {
    flex-shrink: 0;
  }
</style>
