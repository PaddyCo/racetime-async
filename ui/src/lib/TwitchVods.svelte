<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { onDestroy } from "svelte";
  import {
    connectTwitch,
    disconnectTwitch,
    pollTwitchLogin,
    raceVods,
    toCommandError,
    twitchStatus,
  } from "./api";
  import type { TwitchLogin } from "./bindings/TwitchLogin";

  /** `vods` is filled with addresses by racer ID. */
  type Props = { name: string; vods: Record<number, string> };
  let { name, vods = $bindable() }: Props = $props();

  let step = $state<"hidden" | "disconnected" | "confirming" | "loading" | "done">("hidden");
  let login = $state.raw<TwitchLogin>();
  let error = $state("");
  const found = $derived(Object.keys(vods).length);

  let timer: ReturnType<typeof setTimeout> | undefined;
  let gone = false;
  onDestroy(() => {
    gone = true;
    clearTimeout(timer);
  });

  function failed(e: unknown) {
    const { kind, message } = toCommandError(e);
    if (kind === "twitchDisconnected") step = "disconnected";
    else error = message;
  }

  async function begin() {
    try {
      const { available, connected } = await twitchStatus();
      if (!available) return;
      if (connected) await load();
      else step = "disconnected";
    } catch (e) {
      failed(e);
    }
  }
  begin();

  async function load() {
    step = "loading";
    error = "";
    try {
      vods = Object.fromEntries((await raceVods(name)).map(({ racer, url }) => [racer, url]));
      step = "done";
    } catch (e) {
      failed(e);
    }
  }

  async function connect() {
    error = "";
    try {
      login = await connectTwitch();
      if (gone) return;
      step = "confirming";
      wait(login.intervalMs);
      await openUrl(login.url);
    } catch (e) {
      failed(e);
    }
  }

  function wait(ms: number) {
    timer = setTimeout(async () => {
      try {
        const connected = await pollTwitchLogin();
        if (gone || step !== "confirming") return;
        if (connected) await load();
        else wait(ms);
      } catch (e) {
        step = "disconnected";
        failed(e);
      }
    }, ms);
  }

  function cancel() {
    clearTimeout(timer);
    step = "disconnected";
  }

  async function disconnect() {
    error = "";
    try {
      await disconnectTwitch();
      vods = {};
      step = "disconnected";
    } catch (e) {
      failed(e);
    }
  }
</script>

{#if step !== "hidden" || error}
  <div class="twitch">
    {#if error}
      <p role="alert">Twitch: {error}</p>
      {#if step === "loading"}<button onclick={load}>Try again</button>{/if}
    {:else if step === "loading"}
      <p class="muted" role="status">Looking for Twitch VODs…</p>
    {/if}
    {#if step === "disconnected"}
      <p class="muted">Connect Twitch to get links to the racers’ VODs.</p>
      <button onclick={connect}>Connect Twitch</button>
    {:else if step === "confirming" && login}
      <p>Confirm the code <strong>{login.code}</strong> in your browser.</p>
      <button onclick={() => login && openUrl(login.url)}>Open Twitch</button>
      <button onclick={cancel}>Cancel</button>
    {:else if step === "done"}
      <p class="muted">
        {#if found}
          VODs found for {found}
          {found === 1 ? "racer" : "racers"}. They open at the start of the race.
        {:else}
          No Twitch VODs of this race. They may have been deleted.
        {/if}
      </p>
      <button onclick={disconnect}>Disconnect Twitch</button>
    {/if}
  </div>
{/if}

<style>
  .twitch {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem 0.75rem;
    font-size: 0.85rem;
  }

  p {
    margin-right: auto;
  }

  button {
    padding: 0.2rem 0.6rem;
  }

  [role="alert"] {
    color: var(--bad);
  }
</style>
