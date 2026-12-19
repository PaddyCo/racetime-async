import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, expect, test, vi } from "vitest";
import App from "./App.svelte";
import type { ChatMessage } from "./lib/bindings/ChatMessage";
import type { Profile } from "./lib/bindings/Profile";
import type { RaceState } from "./lib/bindings/RaceState";
import type { RoomView } from "./lib/bindings/RoomView";
import type { Standing } from "./lib/bindings/Standing";
import Room from "./lib/Room.svelte";

afterEach(() => {
  clearMocks();
  localStorage.clear();
});

const profile = (name: string): Profile => ({
  name,
  discriminator: name === "You" ? null : "0001",
  pronouns: null,
  avatar: null,
});

const room: RoomView = {
  name: "ootr/calm-boo-1234",
  category: "Ocarina of Time Randomizer",
  goal: "Standard Ruleset",
  info: "Seed: https://example.com/seed/1234",
  startedAt: 0,
  countdownMs: 25_000,
  hasLog: true,
  entrants: [{ profile: profile("Ada"), score: 1200 }],
};

const standing = (id: number, name: string, more: Partial<Standing> = {}): Standing => ({
  id,
  profile: profile(name),
  isYou: name === "You",
  score: null,
  status: "racing",
  timeMs: null,
  place: null,
  comment: null,
  ...more,
});

const running: RaceState = {
  phase: "running",
  elapsedMs: 60_000,
  resumeLeftMs: 0,
  undoLeftMs: 0,
  yourTimeMs: null,
  entered: false,
  notes: "",
  score: null,
  standings: [standing(1, "You"), standing(0, "Ada")],
  events: [],
};
const pending: RaceState = {
  ...running,
  phase: "pending",
  undoLeftMs: 5_000,
  yourTimeMs: 60_000,
};
const complete: RaceState = {
  ...running,
  phase: "complete",
  score: { before: 833, after: 1400 },
  yourTimeMs: 60_000,
  standings: [
    standing(0, "Ada", { status: "finished", timeMs: 50_000, place: 1, comment: "easy" }),
    standing(1, "You", { status: "finished", timeMs: 60_000, place: 2 }),
  ],
  events: [{ atMs: 50_000, racer: 0, name: "Ada", status: "finished", place: 1 }],
};

/** A backend holding one race whose state the test changes. */
function backend(initial: RaceState | null) {
  const fake = {
    state: initial,
    calls: [] as string[],
    chat: [] as ChatMessage[],
    twitch: { available: false, connected: false },
    confirmed: false,
  };
  mockIPC((command, payload) => {
    fake.calls.push(command);
    switch (command) {
      case "open_race":
        return room;
      case "race_state":
        return fake.state;
      case "start_race":
        return (fake.state = { ...running, phase: "countdown", elapsedMs: -25_000 });
      case "cancel_race":
        fake.state = null;
        return;
      case "finish_race":
        return (fake.state = pending);
      case "pause_race":
        return (fake.state = { ...running, phase: "paused" });
      case "resume_race":
        return (fake.state = { ...running, phase: "resuming", resumeLeftMs: 3_000 });
      case "enter_time":
        return (fake.state = {
          ...pending,
          entered: true,
          yourTimeMs: (payload as { ms: number }).ms,
        });
      case "race_chat":
        return fake.chat.slice((payload as { skip: number }).skip);
      case "save_notes":
        fake.calls.push((payload as { notes: string }).notes);
        return;
      case "delete_result":
        return;
      case "undo_end":
        return (fake.state = fake.state?.entered ? null : running);
      case "plugin:opener|open_url":
        fake.calls.push((payload as { url: string }).url);
        return;
      case "twitch_status":
        return fake.twitch;
      case "connect_twitch":
        return { code: "ABCD", url: "https://www.twitch.tv/activate", intervalMs: 20 };
      case "poll_twitch_login":
        return fake.confirmed;
      case "disconnect_twitch":
        return;
      case "race_vods":
        return [{ racer: 0, url: "https://www.twitch.tv/videos/55?t=1h4m2s" }];
      case "active_race":
        return room.name;
      case "list_categories":
        return [];
      case "app_info":
        return { version: "1", userAgent: "", startupError: null };
    }
    throw new Error(`unexpected command ${command}`);
  });
  return fake;
}

const mount = () => {
  const props = { name: room.name, onleave: vi.fn(), ondone: vi.fn() };
  render(Room, props);
  return props;
};
const click = async (name: string) => fireEvent.click(await screen.findByRole("button", { name }));

test("starts and cancels the countdown", async () => {
  backend(null);
  mount();
  await click("Start countdown");
  expect(await screen.findByRole("timer")).toHaveTextContent("-0:00:25");
  expect(screen.queryByRole("button", { name: "Back" })).not.toBeInTheDocument();
  await click("Cancel");
  expect(await screen.findByRole("button", { name: "Start countdown" })).toBeInTheDocument();
});

test("finish can be undone, and results follow once it cannot", async () => {
  const fake = backend(running);
  const { ondone } = mount();
  await click("Finish");
  expect(await screen.findByRole("timer")).toHaveTextContent("0:01:00.0");
  await click("Undo, I’m still racing");
  await click("Finish");
  await screen.findByText("Results in 5…");
  expect(ondone).not.toHaveBeenCalled();

  fake.state = complete;
  expect(await screen.findByText("You finished 2nd of 2!")).toBeInTheDocument();
  expect(screen.queryByText("easy")).not.toBeInTheDocument();
  await click("Comment by Ada");
  expect(screen.getByText("easy")).toBeInTheDocument();
  expect(screen.getByText("1,400")).toBeInTheDocument();
  expect(screen.getByText("(+567)")).toBeInTheDocument();
  expect(screen.getByText("finished 1st")).toBeInTheDocument();
  expect(ondone).toHaveBeenCalledExactlyOnceWith(room.name, true);
});

test("opens the seed link in the browser", async () => {
  const fake = backend(null);
  mount();
  await click("https://example.com/seed/1234");
  await waitFor(() => expect(fake.calls).toContain("https://example.com/seed/1234"));
});

test("returns to the active race after a restart", async () => {
  backend(running);
  render(App);
  expect(await screen.findByRole("button", { name: "Finish" })).toBeInTheDocument();
});

test("pausing stops the clock until the countdown is over", async () => {
  const fake = backend(running);
  mount();
  await click("Pause");
  await screen.findByRole("button", { name: "Continue" });
  expect(screen.queryByRole("button", { name: "Finish" })).not.toBeInTheDocument();
  await new Promise((resolve) => setTimeout(resolve, 250));
  expect(screen.getByRole("timer")).toHaveTextContent("0:01:00.0");

  await click("Continue");
  expect(await screen.findByText("Continues in 3…")).toBeInTheDocument();
  expect(screen.getByRole("timer")).toHaveTextContent("0:01:00.0");
  fake.state = running;
  expect(await screen.findByRole("button", { name: "Finish" })).toBeInTheDocument();
});

test("a typed time is saved, and can be undone", async () => {
  backend(null);
  mount();
  const input = await screen.findByLabelText("Your time");
  await fireEvent.input(input, { target: { value: "1:75:00" } });
  expect(screen.getByRole("button", { name: "Save" })).toBeDisabled();
  await fireEvent.input(input, { target: { value: "1:15:00" } });
  await click("Save 1:15:00");
  expect(await screen.findByRole("timer")).toHaveTextContent("1:15:00.0");
  await click("Undo");
  expect(await screen.findByRole("button", { name: "Start countdown" })).toBeInTheDocument();
  expect(screen.getByLabelText("Your time")).toHaveValue("1:15:00");
});

test("a result can be annotated, and deleted after confirming", async () => {
  const fake = backend({ ...complete, notes: "old" });
  const { onleave, ondone } = mount();
  const notes = await screen.findByLabelText("Notes");
  expect(notes).toHaveValue("old");
  await fireEvent.input(notes, { target: { value: "new" } });
  await fireEvent.change(notes);
  expect(await screen.findByText("Saved")).toBeInTheDocument();
  expect(fake.calls).toContain("new");

  await click("Delete result");
  await click("Keep it");
  await click("Delete result");
  expect(fake.calls).not.toContain("delete_result");
  await click("Yes, delete it");
  await waitFor(() => expect(onleave).toHaveBeenCalledOnce());
  expect(ondone).toHaveBeenLastCalledWith(room.name, false);
});

test("chat is off until asked for, then follows along", async () => {
  const fake = backend(running);
  fake.chat = [{ atMs: -60_000, author: "Ada#0001", text: "glhf" }];
  mount();
  const toggle = await screen.findByLabelText("Show race chat");
  expect(toggle).not.toBeChecked();
  await new Promise((resolve) => setTimeout(resolve, 100));
  expect(fake.calls).not.toContain("race_chat");

  await fireEvent.click(toggle);
  expect(await screen.findByText("glhf")).toBeInTheDocument();
  expect(screen.getByText("before the start")).toBeInTheDocument();
  fake.chat = [...fake.chat, { atMs: 61_000, author: "Brook#0002", text: "oops" }];
  expect(await screen.findByText("oops", {}, { timeout: 2000 })).toBeInTheDocument();
  expect(screen.getAllByText("glhf")).toHaveLength(1);
});

test("keys control the race, but not while typing", async () => {
  const fake = backend(running);
  mount();
  await screen.findByRole("button", { name: "Finish" });
  await fireEvent.keyDown(window, { key: "f", ctrlKey: true });
  expect(fake.calls).not.toContain("finish_race");

  await fireEvent.keyDown(window, { key: "p" });
  await fireEvent.keyDown(await screen.findByRole("button", { name: "Continue" }), { key: "p" });
  await screen.findByText("Continues in 3…");
  fake.state = running;
  await screen.findByRole("button", { name: "Finish" });
  await fireEvent.keyDown(window, { key: "F" });
  await screen.findByText("Results in 5…");
  await fireEvent.keyDown(window, { key: "u" });
  expect(await screen.findByRole("button", { name: "Finish" })).toBeInTheDocument();

  fake.state = { ...complete };
  const notes = await screen.findByLabelText("Notes");
  const before = fake.calls.length;
  await fireEvent.keyDown(notes, { key: "f" });
  expect(fake.calls.length).toBe(before);
});

test("VODs are offered after the race, once Twitch is connected", async () => {
  const fake = backend(running);
  fake.twitch = { available: true, connected: false };
  mount();
  await screen.findByRole("button", { name: "Finish" });
  expect(fake.calls).not.toContain("twitch_status");

  fake.state = complete;
  await fireEvent.click(
    await screen.findByRole("button", { name: "Connect Twitch" }, { timeout: 2000 }),
  );
  expect(await screen.findByText("ABCD")).toBeInTheDocument();
  expect(fake.calls).toContain("https://www.twitch.tv/activate");
  await waitFor(() => expect(fake.calls).toContain("poll_twitch_login"));
  expect(fake.calls).not.toContain("race_vods");
  fake.confirmed = true;

  await click("Twitch VOD of Ada");
  expect(fake.calls).toContain("https://www.twitch.tv/videos/55?t=1h4m2s");
  expect(screen.queryByRole("button", { name: "Twitch VOD of You" })).not.toBeInTheDocument();
  await click("Disconnect Twitch");
  expect(await screen.findByRole("button", { name: "Connect Twitch" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Twitch VOD of Ada" })).not.toBeInTheDocument();
});

test("Twitch is not mentioned in builds that cannot use it", async () => {
  const fake = backend(complete);
  mount();
  await waitFor(() => expect(fake.calls).toContain("twitch_status"));
  await new Promise((resolve) => setTimeout(resolve, 50));
  expect(screen.queryByText(/Twitch/)).not.toBeInTheDocument();
});
