<script lang="ts">
  import { listCategories, toCommandError } from "./api";
  import type { Category } from "./bindings/Category";
  import type { CommandError } from "./bindings/CommandError";
  import ErrorNotice from "./ErrorNotice.svelte";

  const SHOWN = 40;

  let { onpick }: { onpick: (category: Category) => void } = $props();

  let categories = $state.raw<Category[]>();
  let error = $state.raw<CommandError>();
  let filter = $state("");

  const matches = $derived.by(() => {
    const term = filter.trim().toLowerCase();
    return (categories ?? []).filter((c) =>
      [c.name, c.shortName, c.slug].some((text) => text.toLowerCase().includes(term)),
    );
  });

  async function load() {
    error = undefined;
    try {
      categories = await listCategories();
    } catch (e) {
      error = toCommandError(e);
    }
  }
  load();
</script>

<section>
  <label>
    Category
    <input type="search" placeholder="Type a game name" bind:value={filter} />
  </label>
  {#if error}
    <ErrorNotice {error} retry={load} />
  {:else if !categories}
    <p class="muted">Loading categories…</p>
  {:else if matches.length === 0}
    <p class="muted">No category matches “{filter}”.</p>
  {:else}
    <ul>
      {#each matches.slice(0, SHOWN) as category (category.slug)}
        <li>
          <button onclick={() => onpick(category)}>
            {category.name} <span class="muted">{category.shortName}</span>
          </button>
        </li>
      {/each}
    </ul>
    {#if matches.length > SHOWN}
      <p class="muted">{matches.length - SHOWN} more. Keep typing to narrow it down.</p>
    {/if}
  {/if}
</section>

<style>
  section {
    display: grid;
    gap: 1rem;
  }

  label {
    display: grid;
    gap: 0.3rem;
    max-width: 26rem;
  }

  ul {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin: 0;
    padding: 0;
    list-style: none;
  }
</style>
