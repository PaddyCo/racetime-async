import { invoke } from "@tauri-apps/api/core";
import type { AppInfo } from "./bindings/AppInfo";
import type { Category } from "./bindings/Category";
import type { CommandError } from "./bindings/CommandError";
import type { RaceQuery } from "./bindings/RaceQuery";
import type { RaceResults } from "./bindings/RaceResults";
import type { Racer } from "./bindings/Racer";

export const appInfo = () => invoke<AppInfo>("app_info");
export const resumeRequests = () => invoke<void>("resume_requests");
export const listCategories = () => invoke<Category[]>("list_categories");
export const listGoals = (category: string) => invoke<string[]>("list_goals", { category });
export const searchRacers = (term: string) => invoke<Racer[]>("search_racers", { term });
export const findRaces = (query: RaceQuery) => invoke<RaceResults>("find_races", { query });

/** Commands reject with a CommandError, but Tauri itself can reject with a string. */
export function toCommandError(error: unknown): CommandError {
  if (typeof error === "object" && error !== null && "kind" in error && "message" in error) {
    return error as CommandError;
  }
  return { kind: "other", message: String(error) };
}
