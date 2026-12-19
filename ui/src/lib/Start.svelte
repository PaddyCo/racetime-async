<script lang="ts">
  import { raceFromLink, toCommandError } from "./api";

  type Props = { onopen: (race: string) => void; onsearch: () => void };
  let { onopen, onsearch }: Props = $props();

  let link = $state("");
  let error = $state("");

  async function open(event: SubmitEvent) {
    event.preventDefault();
    error = "";
    try {
      onopen(await raceFromLink(link));
    } catch (e) {
      error = toCommandError(e).message;
    }
  }
</script>

<section>
  <h2>Start a race</h2>
  <form onsubmit={open}>
    <label for="link">Race link</label>
    <div class="row">
      <input id="link" placeholder="https://racetime.gg/…" autocomplete="off" bind:value={link} />
      <button class="primary" disabled={!link.trim()}>Open race</button>
    </div>
    {#if error}<p role="alert">{error}</p>{/if}
  </form>
  <p class="muted">No race in mind? Find one by game, racer or number of entrants.</p>
  <div><button onclick={onsearch}>Search for a race</button></div>
</section>

<style>
  section {
    display: grid;
    gap: 1rem;
    padding: 1.5rem;
    background: var(--surface);
    border-radius: 8px;
  }

  form {
    display: grid;
    gap: 0.3rem;
  }

  .row {
    display: flex;
    gap: 0.5rem;
  }

  input {
    flex: 1;
    min-width: 0;
  }

  [role="alert"] {
    color: var(--bad);
  }
</style>
