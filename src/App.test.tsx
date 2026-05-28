import "@testing-library/jest-dom/vitest";
import { render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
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
  })),
}));

test("renders waiting badge from app summary command", async () => {
  render(<App />);

  expect(await screen.findByText("Waiting for input")).toBeInTheDocument();
  expect(screen.getByText("Codex")).toBeInTheDocument();
});
