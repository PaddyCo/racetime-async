<script lang="ts">
  import { statistics, toCommandError } from "./api";
  import type { CommandError } from "./bindings/CommandError";
  import type { Statistics } from "./bindings/Statistics";
  import type { Summary } from "./bindings/Summary";
  import ErrorNotice from "./ErrorNotice.svelte";
  import { formatPercent, formatScore, formatTime } from "./format";
  import ScoreChart from "./ScoreChart.svelte";

  const SHOWN = 25;

  let stats = $state.raw<Statistics>();
  let error = $state.raw<CommandError>();
  let filter = $state("");

  const rated = $derived(
    (stats?.categories ?? []).flatMap((category) =>
      category.goals
        .filter((goal) => goal.scores.length > 0)
        .map((goal) => ({ label: `${category.name}: ${goal.name}`, scores: goal.scores })),
    ),
  );
  let chosen = $state(0);

  const rivals = $derived.by(() => {
    const term = filter.trim().toLowerCase();
    return (stats?.rivals ?? []).filter(({ profile }) =>
      `${profile.name}#${profile.discriminator}`.toLowerCase().includes(term),
    );
  });

  async function load() {
    error = undefined;
    try {
      stats = await statistics();
    } catch (e) {
      error = toCommandError(e);
    }
  }
  load();

  const time = (ms: number | null) => (ms === null ? "–" : formatTime(ms));
  const place = (value: number | null) => value?.toFixed(1) ?? "–";
</script>

{#snippet cells(summary: Summary)}
  <td>{summary.races}</td>
  <td>{place(summary.averagePlace)}</td>
  <td>{formatPercent(summary.averageBeaten)}</td>
  <td>{time(summary.averageTimeMs)}</td>
  <td>{time(summary.bestTimeMs)}</td>
{/snippet}

<h2>Statistics</h2>
{#if error}
  <ErrorNotice {error} retry={load} />
{:else if stats?.overall.races === 0}
  <p class="muted">No races yet. Finish one and your statistics show up here.</p>
{:else if stats}
  <dl>
    <div>
      <dt>Races</dt>
      <dd>{stats.overall.races}</dd>
    </div>
    <div>
      <dt>Finished</dt>
      <dd>{stats.overall.finished}</dd>
    </div>
    <div>
      <dt>Average place</dt>
      <dd>{place(stats.overall.averagePlace)}</dd>
    </div>
    <div>
      <dt>Field beaten</dt>
      <dd>{formatPercent(stats.overall.averageBeaten)}</dd>
    </div>
  </dl>

  <section>
    <h3>By category</h3>
    <div class="scroll">
      <table>
        <thead>
          <tr>
            <th>Category and goal</th>
            <th>Races</th>
            <th>Avg. place</th>
            <th>Field beaten</th>
            <th>Avg. time</th>
            <th>PB</th>
            <th>Score</th>
          </tr>
        </thead>
        {#each stats.categories as category (category.name)}
          <tbody>
            <tr class="category">
              <th scope="rowgroup">{category.name}</th>
              {@render cells(category.summary)}
              <td></td>
            </tr>
            {#each category.goals as goal (goal.name)}
              <tr>
                <th scope="row">{goal.name}</th>
                {@render cells(goal.summary)}
                <td>{goal.scores.length ? formatScore(goal.scores.at(-1)!.score) : "–"}</td>
              </tr>
            {/each}
          </tbody>
        {/each}
      </table>
    </div>
    <p class="muted">
      “Field beaten” is the average share of other racers you beat. A forfeit counts as the place
      behind all finishers, but not towards times.
    </p>
  </section>

  {#if rated.length > 0}
    <section>
      <h3>Estimated score</h3>
      <label>
        Goal
        <select bind:value={chosen}>
          {#each rated as { label }, index (label)}
            <option value={index}>{label}</option>
          {/each}
        </select>
      </label>
      <ScoreChart points={rated[chosen]?.scores ?? []} />
      <p class="muted">
        Calculated like racetime.gg does, starting as a new racer. It is an estimate, because the
        site does not publish everything that goes into it. Every race’s score is in your history.
      </p>
    </section>
  {/if}

  <section>
    <h3>Against other racers</h3>
    <label>
      Find a racer
      <input type="search" placeholder="Name" bind:value={filter} />
    </label>
    {#if rivals.length === 0}
      <p class="muted">You have no record against anyone by that name.</p>
    {:else}
      <div class="scroll">
        <table>
          <thead>
            <tr><th>Racer</th><th>Won</th><th>Lost</th><th>Tied</th><th>Won share</th></tr>
          </thead>
          <tbody>
            {#each rivals.slice(0, SHOWN) as { profile, wins, losses, ties }, index (index)}
              <tr>
                <th scope="row">
                  {profile.name}{#if profile.discriminator}<span class="muted">
                      #{profile.discriminator}
                    </span>{/if}
                </th>
                <td>{wins}</td>
                <td>{losses}</td>
                <td>{ties}</td>
                <td>{formatPercent(wins / (wins + losses + ties))}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
    {#if rivals.length > SHOWN}
      <p class="muted">{rivals.length - SHOWN} more. Type a name to find them.</p>
    {/if}
  </section>
{/if}

<style>
  dl {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(9rem, 1fr));
    gap: 0.75rem;
    margin: 0;
  }

  dl div,
  section {
    padding: 1rem;
    background: var(--surface);
    border-radius: 8px;
  }

  dt {
    color: var(--muted);
  }

  dd {
    margin: 0;
    font-size: 1.75rem;
    font-weight: 700;
  }

  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 0.75rem;
  }

  h3 {
    font-size: 1rem;
  }

  label {
    display: grid;
    gap: 0.3rem;
    max-width: 20rem;
  }

  .scroll {
    overflow-x: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-variant-numeric: tabular-nums;
  }

  th,
  td {
    padding: 0.4rem 0.6rem;
    border-bottom: 1px solid var(--line);
    text-align: right;
    white-space: nowrap;
  }

  th:first-child {
    width: 100%;
    min-width: 12rem;
    text-align: left;
    white-space: normal;
  }

  thead th {
    color: var(--muted);
    font-weight: 500;
  }

  tbody th {
    font-weight: 400;
  }

  .category :is(th, td) {
    font-weight: 600;
  }

  .category ~ tr th {
    padding-left: 1.75rem;
  }
</style>
