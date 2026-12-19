<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { splitLinks } from "./format";

  let { text }: { text: string } = $props();
</script>

<p>
  {#each splitLinks(text) as part, index (index)}{#if part.url}{@render link(
        part.url,
      )}{:else}{part.text}{/if}{/each}
</p>

{#snippet link(url: string)}<button class="link" onclick={() => openUrl(url)}>
    {url}
  </button>{/snippet}

<style>
  p {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
