import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { afterEach, expect, test } from "vitest";
import App from "./App.svelte";
import type { RacePreview } from "./lib/bindings/RacePreview";
import type { HistoryEntry } from "./lib/bindings/HistoryEntry";
import type { RaceQuery } from "./lib/bindings/RaceQuery";
import type { Statistics } from "./lib/bindings/Statistics";
import type { Summary } from "./lib/bindings/Summary";

afterEach(clearMocks);

const race = (name: string): RacePreview => ({
  name,
  goal: "Standard Ruleset",
  info: "",
  entrantsCount: 5,
  startedAt: 0,
  done: name === "ootr/second",
});

type Handlers = Record<string, (payload: never) => unknown>;

/** Answers commands; anything unexpected fails the test. */
function backend(handlers: Handlers) {
  const calls: [string, unknown][] = [];
  const all: Handlers = {
    app_info: () => ({ version: "1.2.3", userAgent: "test", startupError: null }),
    list_categories: () => [
      { slug: "ootr", name: "Ocarina of Time Randomizer", shortName: "OoTR", starred: false },
      { slug: "sm64", name: "Super Mario 64", shortName: "SM64", starred: false },
    ],
    list_goals: () => ["Standard Ruleset"],
    active_race: () => null,
    ...handlers,
  };
  mockIPC((command, payload) => {
    calls.push([command, payload]);
    const handler = all[command];
    if (!handler) throw new Error(`unexpected command ${command}`);
    return handler(payload as never);
  });
  return (command: string) => calls.filter(([name]) => name === command).map(([, p]) => p);
}

const click = async (name: string | RegExp) =>
  fireEvent.click(await screen.findByRole("button", { name }));

test("finds races with the chosen filters and loads more without duplicates", async () => {
  const calls = backend({
    search_racers: () => [{ id: "ada1", name: "Ada#0001" }],
    find_races: ({ query }: { query: RaceQuery }) =>
      query.page === 1
        ? { races: [race("ootr/first"), race("ootr/second")], nextPage: 6 }
        : { races: [race("ootr/second"), race("ootr/three")], nextPage: null },
  });
  render(App);
  await click("Search for a race");

  await fireEvent.input(await screen.findByLabelText("Category"), { target: { value: "oot" } });
  expect(screen.queryByText("Super Mario 64")).not.toBeInTheDocument();
  await click(/^Ocarina/);

  await fireEvent.input(screen.getByLabelText("Minimum entrants"), { target: { value: "5" } });
  await fireEvent.input(screen.getByLabelText("Text"), { target: { value: " keys " } });
  await fireEvent.input(screen.getByLabelText("Racer"), { target: { value: "ada" } });
  await click("Look up");
  await click("Ada#0001");
  await click("Find races");

  expect(await screen.findByText(/first · 5 entrants/)).toBeInTheDocument();
  expect(screen.getByText("Done")).toBeInTheDocument();
  await click("Load more");
  expect(await screen.findByText(/three/)).toBeInTheDocument();
  expect(screen.getAllByRole("listitem")).toHaveLength(3);

  const filters = { category: "ootr", minEntrants: 5, racerId: "ada1", goal: null, text: "keys" };
  expect(calls("find_races")).toEqual([
    { query: { ...filters, page: 1 } },
    { query: { ...filters, page: 6 } },
  ]);
});

test("requests resume only when the user asks after a block", async () => {
  let blocked = true;
  const calls = backend({
    list_categories: () => {
      if (blocked) return Promise.reject({ kind: "blocked", message: "blocked by the site" });
      return [{ slug: "sm64", name: "Super Mario 64", shortName: "SM64", starred: false }];
    },
    resume_requests: () => {
      blocked = false;
    },
  });
  render(App);
  await click("Search for a race");
  expect(await screen.findByRole("alert")).toHaveTextContent("blocked by the site");
  expect(calls("resume_requests")).toHaveLength(0);
  await click("Try again");
  expect(await screen.findByRole("button", { name: /^Super Mario 64/ })).toBeInTheDocument();
});

test("starring moves a category to its own section", async () => {
  const calls = backend({ star_category: () => undefined });
  render(App);
  await click("Search for a race");
  expect(screen.queryByRole("list", { name: "Starred" })).not.toBeInTheDocument();

  await click("Star Super Mario 64");
  const starred = await screen.findByRole("list", { name: "Starred" });
  expect(starred).toHaveTextContent("Super Mario 64");
  expect(starred).not.toHaveTextContent("Ocarina");
  expect(screen.getAllByText("Super Mario 64")).toHaveLength(1);

  await click("Star Super Mario 64");
  await waitFor(() =>
    expect(screen.queryByRole("list", { name: "Starred" })).not.toBeInTheDocument(),
  );
  expect(calls("star_category")).toEqual([
    { slug: "sm64", starred: true },
    { slug: "sm64", starred: false },
  ]);
});

test("opens a pasted race link and loads no categories for it", async () => {
  const calls = backend({
    race_from_link: ({ link }: { link: string }) =>
      link.includes("calm")
        ? "ootr/calm-boo-1234"
        : Promise.reject({ kind: "other", message: "Bad" }),
    open_race: () => new Promise(() => {}),
  });
  render(App);
  const input = await screen.findByLabelText("Race link");
  await fireEvent.input(input, { target: { value: "nonsense" } });
  await click("Open race");
  expect(await screen.findByRole("alert")).toHaveTextContent("Bad");

  await fireEvent.input(input, { target: { value: "https://racetime.gg/ootr/calm-boo-1234" } });
  await click("Open race");
  expect(await screen.findByText("Loading race…")).toBeInTheDocument();
  expect(calls("open_race")).toEqual([{ name: "ootr/calm-boo-1234" }]);
  expect(calls("list_categories")).toHaveLength(0);
});

const summary: Summary = {
  races: 2,
  finished: 1,
  averagePlace: 2.5,
  averageBeaten: 0.4,
  averageTimeMs: 3_600_000,
  bestTimeMs: 3_500_000,
};

test("shows history and opens a race from it", async () => {
  const entry: HistoryEntry = {
    name: "ootr/calm-boo-1234",
    category: "OoTR",
    goal: "Standard Ruleset",
    doneAt: 0,
    timeMs: 3_600_000,
    place: 2,
    fieldSize: 6,
    score: { before: 900, after: 880 },
    entered: false,
    notes: "fun seed",
  };
  const calls = backend({
    history: () => [entry, { ...entry, name: "ootr/b", timeMs: null, place: null, notes: "" }],
    open_race: () => new Promise(() => {}),
  });
  render(App);
  await click("History");
  expect(await screen.findByText("2nd")).toBeInTheDocument();
  expect(screen.getByText("DNF")).toBeInTheDocument();
  expect(screen.getByText("fun seed")).toBeInTheDocument();
  await click("Open ootr/calm-boo-1234");
  expect(calls("open_race")).toEqual([{ name: "ootr/calm-boo-1234" }]);
});

test("shows statistics and finds a rival", async () => {
  const profile = (name: string) => ({
    name,
    discriminator: "0001",
    pronouns: null,
    avatar: null,
  });
  const scores = [1200, 1350, 1300].map((score, index) => ({
    race: `ootr/race-${index}`,
    doneAt: index * 86_400_000,
    score,
  }));
  const stats: Statistics = {
    overall: summary,
    categories: [{ name: "OoTR", summary, goals: [{ name: "Standard Ruleset", summary, scores }] }],
    rivals: [
      { profile: profile("Ada"), wins: 1, losses: 3, ties: 0 },
      { profile: profile("Brook"), wins: 2, losses: 0, ties: 0 },
    ],
  };
  backend({ statistics: () => stats });
  render(App);
  await click("Statistics");
  const cells = async (name: RegExp) =>
    within(await screen.findByRole("row", { name }))
      .getAllByRole("cell")
      .map((cell) => cell.textContent);
  expect(await cells(/Standard Ruleset/)).toEqual([
    "2",
    "2.5",
    "40%",
    "1:00:00",
    "0:58:20",
    "1,300",
  ]);
  expect(await cells(/Ada/)).toEqual(["1", "3", "0", "25%"]);
  const chart = screen.getByRole("img", { name: /now 1,300/ });
  await fireEvent.focus(chart);
  await fireEvent.keyDown(chart, { key: "ArrowLeft" });
  expect(screen.getByRole("status")).toHaveTextContent("1,350");
  expect(screen.getByRole("status")).toHaveTextContent("race-1");

  await fireEvent.input(screen.getByLabelText("Find a racer"), { target: { value: "broo" } });
  expect(screen.queryByRole("row", { name: /Ada/ })).not.toBeInTheDocument();
  expect(screen.getByRole("row", { name: /Brook/ })).toBeInTheDocument();
});

test("explains empty history and statistics", async () => {
  const none = { averagePlace: null, averageBeaten: null, averageTimeMs: null, bestTimeMs: null };
  backend({
    history: () => [],
    statistics: () => ({
      overall: { races: 0, finished: 0, ...none },
      categories: [],
      rivals: [],
    }),
  });
  render(App);
  await click("History");
  expect(await screen.findByText(/No races yet/)).toBeInTheDocument();
  await click("Statistics");
  expect(await screen.findByText(/your statistics show up here/)).toBeInTheDocument();
});

test("explains why the app cannot start", async () => {
  const calls = backend({
    app_info: () => ({ version: "1", userAgent: "", startupError: "the disk is full" }),
  });
  render(App);
  expect(await screen.findByRole("alert")).toHaveTextContent("the disk is full");
  expect(screen.queryByRole("button")).not.toBeInTheDocument();
  expect(calls("active_race")).toHaveLength(0);
});

test("saves a backup and reports problems", async () => {
  const answers = [
    () => false,
    () => true,
    () => Promise.reject({ kind: "other", message: "read-only" }),
  ];
  backend({ history: () => [], export_database: () => answers.shift()!() });
  render(App);
  await click("History");
  await click("Save a backup…");
  expect(screen.getByRole("status").textContent).toBe("");
  await click("Save a backup…");
  expect(await screen.findByText("Backup saved.")).toBeInTheDocument();
  await click("Save a backup…");
  expect(await screen.findByText("No backup saved: read-only")).toBeInTheDocument();
});
