<script lang="ts">
  import type { Standing } from "./bindings/Standing";
  import { formatTime, ordinal } from "./format";

  let { standings }: { standings: Standing[] } = $props();

  const label = {
    racing: "Racing",
    finished: "Finished",
    forfeited: "Forfeited",
    disqualified: "Disqualified",
  };
</script>

<table>
  <thead>
    <tr><th>Place</th><th>Racer</th><th>Score</th><th>Time</th></tr>
  </thead>
  <tbody>
    {#each standings as racer (racer.id)}
      <tr class={{ you: racer.isYou }}>
        <td>{racer.place ? ordinal(racer.place) : "–"}</td>
        <td>
          {racer.name}
          {#if racer.comment}<p class="muted">“{racer.comment}”</p>{/if}
        </td>
        <td>{racer.score ?? "–"}</td>
        <td class={{ out: racer.status === "forfeited" || racer.status === "disqualified" }}>
          {racer.timeMs === null ? label[racer.status] : formatTime(racer.timeMs)}
        </td>
      </tr>
    {/each}
  </tbody>
</table>

<style>
  table {
    width: 100%;
    border-collapse: collapse;
    font-variant-numeric: tabular-nums;
  }

  th {
    color: var(--muted);
    font-weight: 500;
  }

  th,
  td {
    padding: 0.4rem 0.6rem;
    border-bottom: 1px solid var(--line);
    text-align: left;
    vertical-align: top;
    white-space: nowrap;
  }

  /* Only the racer column gives way; the others keep their content whole. */
  td:nth-child(2) {
    width: 100%;
    white-space: normal;
    overflow-wrap: anywhere;
  }

  .you {
    background: var(--raised);
    font-weight: 600;
  }

  .out {
    color: var(--bad);
  }

  td p {
    font-weight: 400;
    font-size: 0.9rem;
  }
</style>
