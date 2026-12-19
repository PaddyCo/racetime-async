<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { SvelteSet } from "svelte/reactivity";
  import type { RoomEntrant } from "./bindings/RoomEntrant";
  import type { Standing } from "./bindings/Standing";
  import { formatScore, formatTime, ordinal } from "./format";

  /** Entrants have no results yet, so only names and scores are shown. */
  type Props = { racers: RoomEntrant[] | Standing[]; vods?: Record<number, string> };
  let { racers, vods = {} }: Props = $props();

  const rows = $derived(
    racers.map((racer, index) => {
      const standing = "id" in racer ? racer : undefined;
      const id = standing?.id ?? index;
      return { ...racer.profile, id, score: racer.score, standing, vod: vods[id] };
    }),
  );
  const hasResults = $derived(rows.some((row) => row.standing));

  const label = { racing: "Racing", finished: "Finished", forfeited: "DNF", disqualified: "DQ" };

  const openComments = new SvelteSet<number>();
  const brokenAvatars = new SvelteSet<string>();

  function toggleComment(id: number) {
    if (!openComments.delete(id)) openComments.add(id);
  }
</script>

<table>
  <thead class="visually-hidden">
    <tr>
      {#if hasResults}<th>Place</th>{/if}
      <th>Racer</th>
      {#if hasResults}<th>Status</th><th>Time</th>{/if}
      <th>Score</th>
    </tr>
  </thead>
  <tbody>
    {#each rows as { id, name, discriminator, pronouns, avatar, score, standing, vod } (id)}
      <tr class={{ you: standing?.isYou }}>
        {#if standing}
          <td class="place">{standing.place ? ordinal(standing.place) : "—"}</td>
        {/if}
        <td class="racer">
          <div>
            {#if avatar && !brokenAvatars.has(avatar)}
              <img
                src={avatar}
                alt=""
                loading="lazy"
                referrerpolicy="no-referrer"
                onerror={() => brokenAvatars.add(avatar)}
              />
            {/if}
            <span class="name">
              {name}{#if discriminator}<span class="muted small">#{discriminator}</span>{/if}
            </span>
            {#if pronouns}<span class="pronouns">{pronouns}</span>{/if}
            {#if standing?.comment}
              <button
                aria-label="Comment by {name}"
                aria-expanded={openComments.has(id)}
                title={standing.comment}
                onclick={() => toggleComment(id)}
              >
                •••
              </button>
            {/if}
            {#if vod}
              <button
                class="vod"
                aria-label="Twitch VOD of {name}"
                title="Watch from the start of the race"
                onclick={() => openUrl(vod)}
              >
                VOD
              </button>
            {/if}
          </div>
          {#if standing?.comment && openComments.has(id)}
            <p class="muted">{standing.comment}</p>
          {/if}
        </td>
        {#if standing}
          <td class={{ muted: standing.status === "racing" }}>{label[standing.status]}</td>
          <td class="number">{standing.timeMs === null ? "—" : formatTime(standing.timeMs)}</td>
        {/if}
        <td class="number muted small">{standing?.isYou ? "" : formatScore(score)}</td>
      </tr>
    {/each}
  </tbody>
</table>

<style>
  table {
    width: 100%;
    border-collapse: collapse;
  }

  td {
    padding: 0.35rem 0.5rem;
    border-bottom: 1px solid var(--line);
    vertical-align: top;
    white-space: nowrap;
    line-height: 1.5rem;
  }

  tr:last-child td {
    border-bottom: 0;
  }

  .place,
  .number {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  /* Only this column gives way; the others keep their content whole. */
  .racer {
    width: 100%;
    white-space: normal;
    overflow-wrap: anywhere;
  }

  .racer div {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 0.4rem;
  }

  img {
    width: 1.5rem;
    height: 1.5rem;
    border-radius: 50%;
    object-fit: cover;
  }

  .small {
    font-size: 0.85rem;
  }

  .pronouns {
    padding: 0 0.35rem;
    border-radius: 4px;
    background: var(--bg);
    color: var(--muted);
    font-size: 0.7rem;
    line-height: 1.2rem;
    text-transform: uppercase;
  }

  button {
    padding: 0 0.35rem;
    border: 0;
    border-radius: 4px;
    background: var(--muted);
    color: var(--bg);
    font-size: 0.6rem;
    line-height: 1rem;
  }

  .vod {
    background: var(--accent);
    color: var(--on-accent);
    font-size: 0.7rem;
    font-weight: 600;
    line-height: 1.2rem;
  }

  .you {
    background: var(--raised);
    box-shadow: inset 3px 0 var(--accent);
    font-weight: 600;
  }
</style>
