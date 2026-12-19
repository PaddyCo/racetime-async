<script lang="ts">
  import type { ScorePoint } from "./bindings/ScorePoint";
  import { formatScore } from "./format";

  let { points }: { points: ScorePoint[] } = $props();

  const HEIGHT = 220;
  const MARGIN = { top: 16, right: 56, bottom: 28, left: 48 };

  let width = $state(600);
  let active = $state<number>();

  const scale = $derived.by(() => {
    const scores = points.map((point) => point.score);
    const [low, high] = [Math.min(...scores), Math.max(...scores)];
    const step = [50, 100, 200, 500, 1000, 2000].find((s) => (high - low) / s <= 4) ?? 5000;
    const bottom = Math.floor(low / step) * step;
    const top = Math.max(Math.ceil(high / step) * step, bottom + step);
    const ticks = [];
    for (let tick = bottom; tick <= top; tick += step) ticks.push(tick);
    return { bottom, top, ticks };
  });

  const x = (index: number) => {
    const space = Math.max(0, width - MARGIN.left - MARGIN.right);
    return MARGIN.left + (points.length > 1 ? (index / (points.length - 1)) * space : space / 2);
  };
  const y = (score: number) => {
    const space = HEIGHT - MARGIN.top - MARGIN.bottom;
    return MARGIN.top + (1 - (score - scale.bottom) / (scale.top - scale.bottom)) * space;
  };

  const path = $derived(
    points.map((point, i) => `${i ? "L" : "M"}${x(i).toFixed(1)} ${y(point.score).toFixed(1)}`),
  );
  const last = $derived(points.at(-1));
  const shown = $derived(active === undefined ? undefined : points[active]);
  const date = (ms: number) => new Date(ms).toLocaleDateString("en", { dateStyle: "medium" });

  function follow(event: PointerEvent & { currentTarget: Element }) {
    const pointer = event.clientX - event.currentTarget.getBoundingClientRect().left;
    const space = width - MARGIN.left - MARGIN.right;
    const index = Math.round(((pointer - MARGIN.left) / space) * (points.length - 1));
    active = Math.min(Math.max(index, 0), points.length - 1);
  }

  function step(event: KeyboardEvent) {
    const move = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    if (!move) return;
    event.preventDefault();
    active = Math.min(Math.max((active ?? points.length - 1) + move, 0), points.length - 1);
  }
</script>

{#if last}
  <div class="chart" bind:clientWidth={width}>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <svg
      {width}
      height={HEIGHT}
      role="img"
      aria-label="Score after each of {points.length} races, now {formatScore(last.score)}"
      tabindex="0"
      onpointermove={follow}
      onpointerleave={() => (active = undefined)}
      onfocus={() => (active ??= points.length - 1)}
      onblur={() => (active = undefined)}
      onkeydown={step}
    >
      {#each scale.ticks as tick (tick)}
        <line class="grid" x1={MARGIN.left} x2={width - MARGIN.right} y1={y(tick)} y2={y(tick)} />
        <text x={MARGIN.left - 8} y={y(tick)} dy="0.32em" text-anchor="end">
          {formatScore(tick)}
        </text>
      {/each}
      {#if points.length > 1}
        <text x={x(0)} y={HEIGHT - 8}>{date(points[0]!.doneAt)}</text>
        <text x={x(points.length - 1)} y={HEIGHT - 8} text-anchor="end">{date(last.doneAt)}</text>
      {/if}
      {#if active !== undefined}
        <line
          class="crosshair"
          x1={x(active)}
          x2={x(active)}
          y1={MARGIN.top}
          y2={HEIGHT - MARGIN.bottom}
        />
      {/if}
      <path d={path.join("")} />
      <circle cx={x(points.length - 1)} cy={y(last.score)} r="4" />
      <text class="value" x={x(points.length - 1) + 10} y={y(last.score)} dy="0.32em">
        {formatScore(last.score)}
      </text>
      {#if shown && active !== undefined}
        <circle cx={x(active)} cy={y(shown.score)} r="5" />
      {/if}
    </svg>
    {#if shown && active !== undefined}
      <div
        class={["tooltip", { flip: x(active) > width / 2 }]}
        role="status"
        style:left="{x(active)}px"
      >
        <strong>{formatScore(shown.score)}</strong>
        <span class="muted">{shown.race.split("/")[1]} · {date(shown.doneAt)}</span>
      </div>
    {/if}
  </div>
{/if}

<style>
  .chart {
    position: relative;
  }

  svg {
    display: block;
  }

  path {
    fill: none;
    stroke: var(--chart);
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  circle {
    fill: var(--chart);
    stroke: var(--surface);
    stroke-width: 2;
  }

  .grid {
    stroke: var(--raised);
  }

  .crosshair {
    stroke: var(--muted);
  }

  text {
    fill: var(--muted);
    font-size: 0.8rem;
    font-variant-numeric: tabular-nums;
  }

  .value {
    fill: var(--text);
    font-weight: 600;
  }

  .tooltip {
    position: absolute;
    top: 0;
    display: grid;
    margin-left: 10px;
    padding: 0.35rem 0.6rem;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: var(--bg);
    font-size: 0.85rem;
    pointer-events: none;
    white-space: nowrap;
  }

  .flip {
    margin-left: -10px;
    transform: translateX(-100%);
  }
</style>
