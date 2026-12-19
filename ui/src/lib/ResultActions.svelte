<script lang="ts">
  import { deleteResult, saveNotes, toCommandError } from "./api";

  type Props = { name: string; notes: string; ondelete: () => void };
  let { name, notes, ondelete }: Props = $props();

  // svelte-ignore state_referenced_locally
  let text = $state(notes);
  let status = $state("");
  let error = $state("");
  let confirming = $state(false);

  async function save() {
    error = "";
    try {
      await saveNotes(name, text);
      status = "Saved";
    } catch (e) {
      error = toCommandError(e).message;
    }
  }

  async function remove() {
    error = "";
    try {
      await deleteResult(name);
      ondelete();
    } catch (e) {
      error = toCommandError(e).message;
    }
  }
</script>

<section>
  <label>
    Notes
    <textarea
      rows="2"
      placeholder="What went well, what did not?"
      bind:value={text}
      oninput={() => (status = "")}
      onchange={save}></textarea>
  </label>
  <div class="row">
    <span class="muted" role="status">{status}</span>
    {#if confirming}
      <span>Delete this result? It disappears from your history and statistics.</span>
      <button class="danger" onclick={remove}>Yes, delete it</button>
      <button onclick={() => (confirming = false)}>Keep it</button>
    {:else}
      <button onclick={() => (confirming = true)}>Delete result</button>
    {/if}
  </div>
  {#if error}<p role="alert">{error}</p>{/if}
</section>

<style>
  section {
    display: grid;
    gap: 0.75rem;
    padding: 1rem;
    background: var(--surface);
    border-radius: 8px;
  }

  label {
    display: grid;
    gap: 0.3rem;
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.75rem;
  }

  [role="status"] {
    margin-right: auto;
  }

  .danger {
    border-color: var(--bad);
    color: var(--bad);
  }

  [role="alert"] {
    color: var(--bad);
  }
</style>
