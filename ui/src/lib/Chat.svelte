<script lang="ts">
  import { tick } from "svelte";
  import { raceChat, toCommandError } from "./api";
  import type { ChatMessage } from "./bindings/ChatMessage";
  import { formatTime } from "./format";
  import LinkedText from "./LinkedText.svelte";

  const POLL_MS = 1000;
  const STORAGE_KEY = "show-chat";

  /** `live` while more messages can become visible. */
  let { name, live }: { name: string; live: boolean } = $props();

  let enabled = $state(localStorage.getItem(STORAGE_KEY) === "yes");
  let messages = $state.raw<ChatMessage[]>([]);
  let error = $state("");
  let list = $state<HTMLOListElement>();
  let loading = false;

  async function load() {
    // Overlapping requests would add the same messages twice.
    if (loading) return;
    loading = true;
    try {
      const more = await raceChat(name, messages.length);
      error = "";
      if (more.length === 0) return;
      const atEnd = !list || list.scrollTop + list.clientHeight >= list.scrollHeight - 40;
      messages = [...messages, ...more];
      if (atEnd) {
        await tick();
        if (list) list.scrollTop = list.scrollHeight;
      }
    } catch (e) {
      error = toCommandError(e).message;
    } finally {
      loading = false;
    }
  }

  function toggle() {
    localStorage.setItem(STORAGE_KEY, enabled ? "yes" : "no");
  }

  $effect(() => {
    if (!enabled) return;
    load();
    if (!live) {
      // One answer may still be on its way from before the race was over.
      const last = setTimeout(load, POLL_MS);
      return () => clearTimeout(last);
    }
    const polling = setInterval(load, POLL_MS);
    return () => clearInterval(polling);
  });
</script>

<section>
  <h3>Chat</h3>
  <label>
    <input type="checkbox" bind:checked={enabled} onchange={toggle} />
    Show race chat
  </label>
  {#if !enabled}
    <p class="muted">Messages appear when they were sent. Racers may talk about the seed.</p>
  {:else}
    {#if error}<p role="alert">{error}</p>{/if}
    {#if messages.length === 0}<p class="muted">No messages yet.</p>{/if}
    <ol bind:this={list}>
      {#each messages as message, index (index)}
        <li>
          <p>
            <strong>{message.author}</strong>
            <span class="muted">
              {message.atMs < 0 ? "before the start" : formatTime(message.atMs)}
            </span>
          </p>
          <LinkedText text={message.text} />
        </li>
      {/each}
    </ol>
  {/if}
</section>

<style>
  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 0.75rem;
    padding: 1rem;
    background: var(--surface);
    border-radius: 8px;
  }

  h3 {
    font-size: 1rem;
  }

  label {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }

  input {
    width: 1.1rem;
    height: 1.1rem;
    accent-color: var(--accent);
  }

  ol {
    display: grid;
    gap: 0.6rem;
    max-height: 26rem;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }

  span {
    font-size: 0.8rem;
  }

  [role="alert"] {
    color: var(--bad);
  }
</style>
