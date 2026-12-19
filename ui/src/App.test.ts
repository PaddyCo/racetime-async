import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, expect, test } from "vitest";
import App from "./App.svelte";
import type { RacePreview } from "./lib/bindings/RacePreview";
import type { RaceQuery } from "./lib/bindings/RaceQuery";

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
    app_info: () => ({ version: "1.2.3", userAgent: "test" }),
    list_categories: () => [
      { slug: "ootr", name: "Ocarina of Time Randomizer", shortName: "OoTR" },
      { slug: "sm64", name: "Super Mario 64", shortName: "SM64" },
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

  await fireEvent.input(await screen.findByLabelText("Category"), { target: { value: "oot" } });
  expect(screen.queryByText("Super Mario 64")).not.toBeInTheDocument();
  await click(/Ocarina/);

  await fireEvent.input(screen.getByLabelText("Minimum entrants"), { target: { value: "5" } });
  await fireEvent.input(screen.getByLabelText("Racer"), { target: { value: "ada" } });
  await click("Look up");
  await click("Ada#0001");
  await click("Find races");

  expect(await screen.findByText(/first · 5 entrants/)).toBeInTheDocument();
  expect(screen.getByText("Done")).toBeInTheDocument();
  await click("Load more");
  expect(await screen.findByText(/three/)).toBeInTheDocument();
  expect(screen.getAllByRole("listitem")).toHaveLength(3);

  const filters = { category: "ootr", minEntrants: 5, racerId: "ada1", goal: null };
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
      return [{ slug: "sm64", name: "Super Mario 64", shortName: "SM64" }];
    },
    resume_requests: () => {
      blocked = false;
    },
  });
  render(App);
  expect(await screen.findByRole("alert")).toHaveTextContent("blocked by the site");
  expect(calls("resume_requests")).toHaveLength(0);
  await click("Try again");
  expect(await screen.findByRole("button", { name: /Super Mario 64/ })).toBeInTheDocument();
});
