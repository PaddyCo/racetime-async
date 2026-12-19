import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { render, screen } from "@testing-library/svelte";
import { afterEach, expect, test } from "vitest";
import App from "./App.svelte";

afterEach(clearMocks);

test("shows the version reported by the backend", async () => {
  mockIPC((command) => {
    expect(command).toBe("app_info");
    return { version: "1.2.3", userAgent: "test-agent" };
  });
  render(App);
  expect(await screen.findByText("Version 1.2.3")).toBeInTheDocument();
  expect(screen.getByText("test-agent")).toBeInTheDocument();
});

test("reports a backend failure", async () => {
  mockIPC(() => Promise.reject("boom"));
  render(App);
  expect(await screen.findByRole("alert")).toHaveTextContent("boom");
});
