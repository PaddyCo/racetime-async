import { invoke } from "@tauri-apps/api/core";
import type { AppInfo } from "./bindings/AppInfo";
import type { Category } from "./bindings/Category";
import type { ChatMessage } from "./bindings/ChatMessage";
import type { CommandError } from "./bindings/CommandError";
import type { HistoryEntry } from "./bindings/HistoryEntry";
import type { RaceQuery } from "./bindings/RaceQuery";
import type { RaceResults } from "./bindings/RaceResults";
import type { RaceState } from "./bindings/RaceState";
import type { Racer } from "./bindings/Racer";
import type { RoomView } from "./bindings/RoomView";
import type { RacerVod } from "./bindings/RacerVod";
import type { Statistics } from "./bindings/Statistics";
import type { TwitchLogin } from "./bindings/TwitchLogin";
import type { TwitchStatus } from "./bindings/TwitchStatus";

export const appInfo = () => invoke<AppInfo>("app_info");
export const resumeRequests = () => invoke<void>("resume_requests");
export const listCategories = () => invoke<Category[]>("list_categories");
export const starCategory = (slug: string, starred: boolean) =>
  invoke<void>("star_category", { slug, starred });
/** Rejects when the link does not point to a race. */
export const raceFromLink = (link: string) => invoke<string>("race_from_link", { link });
export const listGoals = (category: string) => invoke<string[]>("list_goals", { category });
export const searchRacers = (term: string) => invoke<Racer[]>("search_racers", { term });
export const findRaces = (query: RaceQuery) => invoke<RaceResults>("find_races", { query });

export const openRace = (name: string) => invoke<RoomView>("open_race", { name });
export const activeRace = () => invoke<string | null>("active_race");
export const raceState = (name: string) => invoke<RaceState | null>("race_state", { name });
export const startRace = (name: string) => invoke<RaceState>("start_race", { name });
export const cancelRace = (name: string) => invoke<void>("cancel_race", { name });
export const finishRace = (name: string) => invoke<RaceState>("finish_race", { name });
export const forfeitRace = (name: string) => invoke<RaceState>("forfeit_race", { name });
export const pauseRace = (name: string) => invoke<RaceState>("pause_race", { name });
export const resumeRace = (name: string) => invoke<RaceState>("resume_race", { name });
export const enterTime = (name: string, ms: number) =>
  invoke<RaceState>("enter_time", { name, ms });
/** Resolves to null if the time was typed in: then you have not started. */
export const undoEnd = (name: string) => invoke<RaceState | null>("undo_end", { name });

export const history = () => invoke<HistoryEntry[]>("history");
export const statistics = () => invoke<Statistics>("statistics");
export const saveNotes = (name: string, notes: string) =>
  invoke<void>("save_notes", { name, notes });
export const deleteResult = (name: string) => invoke<void>("delete_result", { name });

/** The chat so far, without the first `skip` messages. */
export const raceChat = (name: string, skip: number) =>
  invoke<ChatMessage[]>("race_chat", { name, skip });
/** Resolves to false if the user cancels. */
export const exportDatabase = () => invoke<boolean>("export_database");

export const twitchStatus = () => invoke<TwitchStatus>("twitch_status");
export const connectTwitch = () => invoke<TwitchLogin>("connect_twitch");
/** Resolves to whether the user has confirmed the code by now. */
export const pollTwitchLogin = () => invoke<boolean>("poll_twitch_login");
export const disconnectTwitch = () => invoke<void>("disconnect_twitch");
/** Rejects until the race is complete. */
export const raceVods = (name: string) => invoke<RacerVod[]>("race_vods", { name });

/** Commands reject with a CommandError, but Tauri itself can reject with a string. */
export function toCommandError(error: unknown): CommandError {
  if (typeof error === "object" && error !== null && "kind" in error && "message" in error) {
    return error as CommandError;
  }
  return { kind: "other", message: String(error) };
}
