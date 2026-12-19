<script lang="ts">
  import { resumeRequests } from "./api";
  import type { CommandError } from "./bindings/CommandError";

  let { error, retry }: { error: CommandError; retry: () => void } = $props();

  async function tryAgain() {
    if (error.kind === "blocked") await resumeRequests();
    retry();
  }
</script>

<div role="alert">
  <p>{error.message}</p>
  <button onclick={tryAgain}>Try again</button>
</div>

<style>
  div {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    padding: 0.75rem 1rem;
    border: 1px solid var(--bad);
    border-radius: 6px;
  }
</style>
