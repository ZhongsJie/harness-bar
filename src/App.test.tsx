import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { App } from "./App";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => ({
    provider: {
      id: "codex",
      name: "Codex",
      status: "waiting",
      usagePercent: 68,
      usageSource: "status",
      resetLabel: "Resets in 2d 14h",
      fiveHourUsedSeconds: 7200,
      fiveHourLimitSeconds: 18000,
      fiveHourUsagePercent: 40,
      weeklyUsedSeconds: 36000,
      currentSessionSeconds: 1200,
      sessionCountThisWeek: 5,
      tasksThisWeek: 42,
      activeSecondsThisWeek: 66960,
      interventionsThisWeek: 7,
      averageTaskSeconds: 1560,
      planLabel: "ChatGPT Plus",
      modelLabel: "GPT-5.1-Codex",
      creditsLabel: "available",
    },
    weeklyUsage: [],
    recentActivity: [],
    sessionSummaries: [],
  })),
}));

afterEach(() => {
  cleanup();
});

test("renders waiting badge from app summary command", async () => {
  render(<App />);

  expect(await screen.findByText("Waiting for input")).toBeInTheDocument();
  expect(screen.getByText("Codex")).toBeInTheDocument();
});

test("opens provider modal and shows codex configured", async () => {
  render(<App />);

  fireEvent.click(screen.getByLabelText("Add provider"));

  expect(await screen.findByRole("dialog", { name: "Add provider" })).toBeInTheDocument();
  expect(screen.getByText("AI coding agent by OpenAI")).toBeInTheDocument();
  expect(screen.getByText("Configured")).toBeInTheDocument();
  expect(screen.getAllByText("Coming soon").length).toBeGreaterThan(0);
});
