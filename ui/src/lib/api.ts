import { invoke } from "@tauri-apps/api/core";
import type { AppInfo } from "./bindings/AppInfo";

export const appInfo = (): Promise<AppInfo> => invoke("app_info");
