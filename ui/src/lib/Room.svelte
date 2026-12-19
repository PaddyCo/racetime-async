<script lang="ts">
  import {
    cancelRace,
    enterTime,
    finishRace,
    forfeitRace,
    openRace,
    pauseRace,
    raceState,
    resumeRace,
    startRace,
    toCommandError,
    undoEnd,
  } from "./api";
  import type { CommandError } from "./bindings/CommandError";
  import type { FeedEvent } from "./bindings/FeedEvent";
  import type { RaceState } from "./bindings/RaceState";
  import type { RoomView } from "./bindings/RoomView";
  import Chat from "./Chat.svelte";
  import ErrorNotice from "./ErrorNotice.svelte";
  import { formatAge, formatChange, formatScore, formatTime, ordinal, parseTime } from "./format";
  import ResultActions from "./ResultActions.svelte";
  import Leaderboard from "./Leaderboard.svelte";
  import LinkedText from "./LinkedText.svelte";
  import TwitchVods from "./TwitchVods.svelte";

  const POLL_MS = 500;
  const TICK_MS = 100;

  type Props = { name: string; onleave: () => void; ondone: (name: string, done: boolean) => void };
  let { name, onleave, ondone }: Props = $props();

  let room = $state.raw<RoomView>();
  let race = $state.raw<RaceState | null>(null);
  let loadError = $state.raw<CommandError>();
  let actionError = $state("");
  let busy = $state(false);
  let vods = $state.raw<Record<number, string>>({});
  let typedTime = $state("");
  const typedMs = $derived(parseTime(typedTime));

  // The backend owns the clock. Between its answers we only animate.
  let receivedAt = 0;
  let sinceAnswer = $state(0);
  // Bumped on every answer, so one that was overtaken can be dropped.
  let answers = 0;

  const live = $derived(race !== null && race.phase !== "complete");
  const resumeLeft = $derived(Math.max(0, (race?.resumeLeftMs ?? 0) - sinceAnswer));
  const elapsed = $derived.by(() => {
    if (!race) return 0;
    if (race.phase === "paused") return race.elapsedMs;
    return race.elapsedMs + Math.max(0, sinceAnswer - race.resumeLeftMs);
  });
  const clock = $derived.by(() => {
    if (!race) return formatTime(0, true);
    if (race.yourTimeMs !== null) return formatTime(race.yourTimeMs, true);
    return elapsed < 0 ? `-${formatTime(-elapsed + 999)}` : formatTime(elapsed, true);
  });
  const you = $derived(race?.standings.find((racer) => racer.isYou));

  function show(next: RaceState | null) {
    const justDone = next?.phase === "complete" && race?.phase !== "complete";
    race = next;
    receivedAt = performance.now();
    sinceAnswer = 0;
    answers += 1;
    if (justDone) ondone(name, true);
  }

  async function load() {
    loadError = undefined;
    try {
      room = await openRace(name);
      show(await raceState(name));
    } catch (e) {
      loadError = toCommandError(e);
    }
  }
  load();

  async function poll() {
    const before = answers;
    try {
      const next = await raceState(name);
      if (answers === before) show(next);
    } catch (e) {
      actionError = toCommandError(e).message;
    }
  }

  async function act(action: (name: string) => Promise<RaceState | null | void>) {
    busy = true;
    actionError = "";
    try {
      show((await action(name)) ?? null);
    } catch (e) {
      actionError = toCommandError(e).message;
    } finally {
      busy = false;
    }
  }

  /** Forfeiting is left out on purpose: it should take a deliberate click. */
  function shortcut(event: KeyboardEvent) {
    const typing =
      event.target instanceof Element && event.target.closest("input, textarea, select");
    if (typing || busy || event.repeat || event.ctrlKey || event.altKey || event.metaKey) return;
    const actions: Record<string, (name: string) => Promise<RaceState | null>> = {
      "running f": finishRace,
      "running p": pauseRace,
      "resuming p": pauseRace,
      "paused p": resumeRace,
      "pending u": undoEnd,
    };
    const action = actions[`${race?.phase} ${event.key.toLowerCase()}`];
    if (!action) return;
    event.preventDefault();
    act(action);
  }

  $effect(() => {
    if (!live) return;
    const polling = setInterval(poll, POLL_MS);
    const ticking = setInterval(() => (sinceAnswer = performance.now() - receivedAt), TICK_MS);
    return () => {
      clearInterval(polling);
      clearInterval(ticking);
    };
  });

  function describe(event: FeedEvent): string {
    if (event.status === "finished") return `finished ${ordinal(event.place ?? 0)}`;
    return event.status === "forfeited" ? "forfeited" : "was disqualified";
  }
</script>

<svelte:window onkeydown={shortcut} />

{#if !live}
  <div><button onclick={onleave}>Back</button></div>
{/if}

{#if loadError}
  <ErrorNotice error={loadError} retry={load} />
{:else if !room}
  <p class="muted" role="status">Loading race…</p>
{:else}
  <header>
    <h2>{room.goal}</h2>
    <p class="muted">
      {room.category} · {name.split("/")[1]} · raced {formatAge(room.startedAt)}
    </p>
  </header>

  <section>
    <h3>Race info</h3>
    {#if room.info}
      <LinkedText text={room.info} />
    {:else}
      <p class="muted">No info was given for this race.</p>
    {/if}
    {#if !room.hasLog}
      <p class="muted">
        racetime.gg has no log of this race, so forfeits only show up once you are done.
      </p>
    {/if}
  </section>

  <div class="columns">
    <section class="clock">
      {#if !race}<h3>Race it now</h3>{/if}
      <div
        role="timer"
        aria-label="Race clock"
        class={{
          countdown: race?.phase === "countdown" || race?.phase === "paused" || resumeLeft > 0,
        }}
      >
        {clock}
      </div>
      {#if !race}
        <p class="muted">
          Get the seed ready first. The race begins {Math.round(room.countdownMs / 1000)} seconds after
          you start.
        </p>
        <button class="primary" disabled={busy} onclick={() => act(startRace)}>
          Start countdown
        </button>
      {:else if race.phase === "countdown"}
        <button disabled={busy} onclick={() => act(cancelRace)}>Cancel</button>
      {:else if race.phase === "running"}
        <div class="buttons">
          <button class="primary" disabled={busy} onclick={() => act(finishRace)}>Finish</button>
          <button disabled={busy} onclick={() => act(pauseRace)}>Pause</button>
          <button disabled={busy} onclick={() => act(forfeitRace)}>Forfeit</button>
        </div>
      {:else if race.phase === "paused"}
        <p>Paused. So is everyone else.</p>
        <div class="buttons">
          <button class="primary" disabled={busy} onclick={() => act(resumeRace)}>Continue</button>
          <button disabled={busy} onclick={() => act(forfeitRace)}>Forfeit</button>
        </div>
      {:else if race.phase === "resuming"}
        <p role="status">Continues in {Math.ceil(resumeLeft / 1000)}…</p>
        <button disabled={busy} onclick={() => act(pauseRace)}>Pause</button>
      {:else if race.phase === "pending"}
        <p>Results in {Math.ceil(Math.max(0, race.undoLeftMs - sinceAnswer) / 1000)}…</p>
        <button disabled={busy} onclick={() => act(undoEnd)}>
          {race.entered ? "Undo" : "Undo, I’m still racing"}
        </button>
      {:else if you?.place}
        <p class="result">You finished {ordinal(you.place)} of {race.standings.length}!</p>
      {:else}
        <p class="result">You forfeited.</p>
      {/if}
      {#if race?.score}
        <p>
          Estimated score: <strong>{formatScore(race.score.after)}</strong>
          <span class="muted">({formatChange(race.score)})</span>
        </p>
      {/if}
      {#if live && race?.phase !== "countdown"}
        <p class="muted keys">
          {#if race?.phase === "pending"}
            <kbd>U</kbd> undo
          {:else}
            {#if race?.phase === "running"}<kbd>F</kbd> finish{/if}
            <kbd>P</kbd>
            {race?.phase === "paused" ? "continue" : "pause"}
          {/if}
        </p>
      {/if}
      {#if actionError}<p role="alert">{actionError}</p>{/if}
    </section>
    {#if !race}
      <section>
        <h3>Already raced it?</h3>
        <p class="muted">Enter your time to see how you placed.</p>
        <form
          onsubmit={(event) => {
            event.preventDefault();
            if (typedMs) act((name) => enterTime(name, typedMs));
          }}
        >
          <label>
            Your time
            <input placeholder="1:23:45" autocomplete="off" bind:value={typedTime} />
          </label>
          <button class="primary" disabled={busy || !typedMs}>
            {typedMs ? `Save ${formatTime(typedMs)}` : "Save"}
          </button>
        </form>
        {#if typedTime.trim() && !typedMs}
          <p class="muted">Write it as hours:minutes:seconds, or minutes:seconds.</p>
        {/if}
      </section>
    {/if}
  </div>

  {#if race?.phase === "complete"}
    <ResultActions
      {name}
      notes={race.notes}
      ondelete={() => {
        ondone(name, false);
        onleave();
      }}
    />
  {/if}

  <div class={["columns", { board: race }]}>
    <section>
      <h3>{race ? "Leaderboard" : `Entrants (${room.entrants.length})`}</h3>
      <Leaderboard racers={race ? race.standings : room.entrants} {vods} />
      {#if race?.phase === "complete"}<TwitchVods {name} bind:vods />{/if}
    </section>
    {#if race}
      <div class="side">
        <section>
          <h3>Feed</h3>
          {#if race.events.length === 0}<p class="muted">Nothing has happened yet.</p>{/if}
          <ol aria-live="polite">
            {#each race.events as event (event.racer)}
              <li>
                <time class="muted">{formatTime(event.atMs)}</time>
                <span><strong>{event.name}</strong> {describe(event)}</span>
              </li>
            {/each}
          </ol>
        </section>
        {#if room.hasLog}<Chat {name} {live} />{/if}
      </div>
    {/if}
  </div>
{/if}

<style>
  section {
    display: grid;
    align-content: start;
    gap: 0.75rem;
    padding: 1rem;
    background: var(--surface);
    border-radius: 8px;
  }

  h3 {
    font-size: 1rem;
  }

  .clock {
    justify-items: center;
    text-align: center;
  }

  [role="timer"] {
    font-size: 3.5rem;
    font-weight: 700;
    line-height: 1.1;
    font-variant-numeric: tabular-nums;
  }

  .countdown {
    color: var(--warn);
  }

  .result {
    font-size: 1.25rem;
    font-weight: 600;
  }

  [role="alert"] {
    color: var(--bad);
  }

  .buttons {
    display: flex;
    gap: 0.75rem;
  }

  .columns {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(20rem, 100%), 1fr));
    gap: 1.25rem;
  }

  .side {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 1.25rem;
  }

  .keys {
    font-size: 0.85rem;
  }

  kbd {
    padding: 0.05rem 0.4rem;
    border: 1px solid var(--line);
    border-radius: 4px;
    font: inherit;
  }

  .board {
    grid-template-columns: minmax(0, 2fr) minmax(0, 1fr);
    align-items: start;
  }

  @media (max-width: 52rem) {
    .board {
      grid-template-columns: minmax(0, 1fr);
    }
  }

  form {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: 0.5rem;
  }

  label {
    display: grid;
    gap: 0.3rem;
  }

  ol {
    display: grid;
    gap: 0.4rem;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  ol li {
    display: flex;
    gap: 0.75rem;
    font-variant-numeric: tabular-nums;
  }
</style>
