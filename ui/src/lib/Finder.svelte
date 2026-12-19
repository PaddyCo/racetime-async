<script lang="ts">
  import { findRaces, listGoals, toCommandError } from "./api";
  import type { Category } from "./bindings/Category";
  import type { CommandError } from "./bindings/CommandError";
  import type { RacePreview } from "./bindings/RacePreview";
  import type { RaceQuery } from "./bindings/RaceQuery";
  import type { Racer } from "./bindings/Racer";
  import CategoryPicker from "./CategoryPicker.svelte";
  import ErrorNotice from "./ErrorNotice.svelte";
  import { formatAge } from "./format";
  import RacerPicker from "./RacerPicker.svelte";

  let { onopen }: { onopen: (race: string) => void } = $props();

  let category = $state.raw<Category>();
  let goals = $state.raw<string[]>([]);
  let goal = $state("");
  let text = $state("");
  let minEntrants = $state<number | null>(null);
  let racer = $state.raw<Racer>();

  let races = $state.raw<RacePreview[]>();
  let query = $state.raw<RaceQuery>();
  let nextPage = $state.raw<number | null>(null);
  let busy = $state(false);
  let error = $state.raw<CommandError>();

  async function pickCategory(choice: Category | undefined) {
    category = choice;
    goals = [];
    goal = "";
    races = undefined;
    nextPage = null;
    error = undefined;
    if (!choice) return;
    try {
      const loaded = await listGoals(choice.slug);
      if (category === choice) goals = loaded;
    } catch {
      // The goal filter is optional; searching still works without it.
    }
  }

  function search() {
    if (!category) return;
    races = undefined;
    nextPage = null;
    load({
      category: category.slug,
      minEntrants: minEntrants || null,
      racerId: racer?.id ?? null,
      goal: goal || null,
      text: text.trim() || null,
      page: 1,
    });
  }

  export function markDone(name: string, done: boolean) {
    races = races?.map((race) => (race.name === name ? { ...race, done } : race));
  }

  function loadMore() {
    if (query && nextPage) load({ ...query, page: nextPage });
  }

  async function load(wanted: RaceQuery) {
    query = wanted;
    busy = true;
    error = undefined;
    try {
      const results = await findRaces(wanted);
      if (query !== wanted) return;
      // Pages shift when new races finish, so one can show up twice.
      const known = new Set(races?.map((race) => race.name));
      races = [...(races ?? []), ...results.races.filter((race) => !known.has(race.name))];
      nextPage = results.nextPage;
    } catch (e) {
      if (query === wanted) error = toCommandError(e);
    } finally {
      if (query === wanted) busy = false;
    }
  }
</script>

{#if !category}
  <CategoryPicker onpick={pickCategory} />
{:else}
  <header>
    <h2>{category.name}</h2>
    <button onclick={() => pickCategory(undefined)} disabled={busy}>Change category</button>
  </header>

  <section class="filters">
    <label>
      Minimum entrants
      <input type="number" min="1" placeholder="Any" bind:value={minEntrants} />
    </label>
    <label>
      Goal
      <select bind:value={goal}>
        <option value="">Any</option>
        {#each goals as name (name)}
          <option>{name}</option>
        {/each}
      </select>
    </label>
    <label>
      Text
      <input
        type="search"
        placeholder="In title or description"
        bind:value={text}
        onkeydown={(event) => {
          if (event.key === "Enter" && !busy) search();
        }}
      />
    </label>
    <RacerPicker bind:racer />
    <button class="primary" onclick={search} disabled={busy}>Find races</button>
  </section>

  {#if races && races.length > 0}
    <ul>
      {#each races as race (race.name)}
        <li>
          <div>
            <h3>{race.goal}</h3>
            <p class="muted">
              {race.name.split("/")[1]} · {race.entrantsCount}
              {race.entrantsCount === 1 ? "entrant" : "entrants"} ·
              <time
                datetime={new Date(race.startedAt).toISOString()}
                title={new Date(race.startedAt).toLocaleString()}
              >
                {formatAge(race.startedAt)}
              </time>
            </p>
            {#if race.info}<p class="info">{race.info}</p>{/if}
          </div>
          {#if race.done}<span class="done">Done</span>{/if}
          <button onclick={() => onopen(race.name)} aria-label="Open {race.name}">Open</button>
        </li>
      {/each}
    </ul>
  {:else if races && !busy}
    <p class="muted">
      {nextPage ? "No match among the races read so far." : "No race matches these filters."}
    </p>
  {/if}

  {#if error}
    <ErrorNotice {error} retry={() => query && load(query)} />
  {:else if busy}
    <p class="muted" role="status">Searching. This might take some time…</p>
  {:else if nextPage}
    <button onclick={loadMore}>Load more</button>
  {/if}
{/if}

<style>
  header,
  .filters {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: 1rem;
  }

  header {
    align-items: center;
  }

  .filters {
    padding: 1rem;
    background: var(--surface);
    border-radius: 8px;
  }

  label {
    display: grid;
    gap: 0.3rem;
  }

  input[type="number"] {
    width: 9rem;
  }

  ul {
    display: grid;
    /* Without the 0, long text would widen the whole list. */
    grid-template-columns: minmax(0, 1fr);
    gap: 0.5rem;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    padding: 0.75rem 1rem;
    background: var(--surface);
    border-radius: 8px;
  }

  li div {
    min-width: 0;
  }

  h3 {
    font-size: 1rem;
  }

  li button {
    flex-shrink: 0;
  }

  .info {
    display: -webkit-box;
    overflow: hidden;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }

  .done {
    flex-shrink: 0;
    margin-left: auto;
    color: var(--accent);
    font-weight: 600;
  }
</style>
