<script lang="ts">
  import { listCategories, starCategory, toCommandError } from "./api";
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

  const starred = $derived(matches.filter((c) => c.starred));
  const others = $derived(matches.filter((c) => !c.starred));

  async function toggleStar({ slug, starred }: Category) {
    try {
      await starCategory(slug, !starred);
      categories = categories?.map((c) => (c.slug === slug ? { ...c, starred: !starred } : c));
    } catch (e) {
      error = toCommandError(e);
    }
  }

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
    {#if starred.length > 0}
      <h3 id="starred">Starred</h3>
      {@render list(starred, "starred")}
    {/if}
    {#if others.length > 0}
      <h3 id="others">{starred.length > 0 ? "Other categories" : "Categories"}</h3>
      {@render list(others.slice(0, SHOWN), "others")}
    {/if}
    {#if others.length > SHOWN}
      <p class="muted">{others.length - SHOWN} more. Type a name to find them.</p>
    {/if}
  {/if}
</section>

{#snippet list(shown: Category[], heading: string)}
  <ul aria-labelledby={heading}>
    {#each shown as category (category.slug)}
      <li>
        <button class="pick" onclick={() => onpick(category)}>
          {category.name} <span class="muted">{category.shortName}</span>
        </button>
        <button
          class={["star", { on: category.starred }]}
          aria-pressed={category.starred}
          aria-label="Star {category.name}"
          title={category.starred ? "Remove star" : "Star"}
          onclick={() => toggleStar(category)}
        >
          {category.starred ? "★" : "☆"}
        </button>
      </li>
    {/each}
  </ul>
{/snippet}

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

  h3 {
    font-size: 1rem;
  }

  li {
    display: flex;
  }

  .pick {
    border-radius: 6px 0 0 6px;
    text-align: left;
  }

  .star {
    margin-left: -1px;
    border-radius: 0 6px 6px 0;
    color: var(--muted);
  }

  .star.on {
    color: var(--warn);
  }

  li button:hover,
  li button:focus-visible {
    z-index: 1;
  }
</style>
