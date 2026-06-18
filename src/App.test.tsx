import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { App, type AppSummary } from "./App";

const { invokeMock, listenMock, setupStatusResponse, summaryResponse, visibilityHandlers, summaryUpdatedHandlers } = vi.hoisted(() => {
  const summaryResponse: AppSummary = {
    provider: {
      id: "codex",
      name: "Codex",
      status: "waiting",
      usagePercent: 68,
      usageSource: "status",
      resetLabel: "UTC fallback should not render",
      fiveHourResetAt: "2026-06-01T02:32:00Z",
      fiveHourUsedSeconds: 7200,
      fiveHourLimitSeconds: 18000,
      fiveHourUsagePercent: 40,
      weeklyUsagePercent: 43,
      weeklyResetAt: "2026-06-08T02:32:00Z",
      weeklyUsedSeconds: 36000,
      currentSessionSeconds: 1200,
      sessionCountThisWeek: 5,
      tasksThisWeek: 42,
      tokenCountThisWeek: 12_345,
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
  };
  const setupStatusResponse = {
    codexHooksInstalled: true,
    notifications: {
      enabled: true,
      systemStatus: {
        authorizationStatus: "authorized",
        alertSetting: "enabled",
        notificationCenterSetting: "enabled",
      },
    },
  };
  const defaultInvoke = async (command?: string) => {
    if (command === "get_setup_status") return setupStatusResponse;
    return summaryResponse;
  };
  const visibilityHandlers: Array<(event: { payload: boolean }) => void> = [];
  const summaryUpdatedHandlers: Array<(event: { payload: boolean }) => void> = [];
  return {
    summaryResponse,
    setupStatusResponse,
    visibilityHandlers,
    summaryUpdatedHandlers,
    invokeMock: vi.fn<(_command?: string, _args?: unknown) => Promise<unknown>>(defaultInvoke),
    listenMock: vi.fn(async (event: string, handler: (event: { payload: boolean }) => void) => {
      if (event === "harness-bar://popover-visibility") {
        visibilityHandlers.push(handler);
      } else if (event === "harness-bar://summary-updated") {
        summaryUpdatedHandlers.push(handler);
      }
      return vi.fn();
    }),
  };
});

vi.mock("@tauri-apps/api/core", () => ({
  invoke: invokeMock,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: listenMock,
}));

beforeEach(() => {
  Object.defineProperty(window, "__TAURI_INTERNALS__", {
    configurable: true,
    value: {},
  });
});

afterEach(() => {
  cleanup();
  window.history.pushState({}, "", "/");
  delete (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;
  visibilityHandlers.length = 0;
  summaryUpdatedHandlers.length = 0;
  invokeMock.mockReset();
  invokeMock.mockImplementation(async (command?: string) => {
    if (command === "get_setup_status") return setupStatusResponse;
    return summaryResponse;
  });
  listenMock.mockClear();
  vi.useRealTimers();
});

function commandCallCount(command: string): number {
  return invokeMock.mock.calls.filter(([calledCommand]) => calledCommand === command).length;
}

test("renders the main popover shell before the first summary arrives", () => {
  invokeMock.mockImplementationOnce(() => new Promise(() => {}));

  render(<App />);

  expect(screen.getByText("Codex")).toBeInTheDocument();
  expect(screen.getByText("Codex active")).toBeInTheDocument();
  expect(screen.getByText("-- tokens")).toBeInTheDocument();
  expect(screen.getByText("No active sessions")).toBeInTheDocument();
  expect(screen.queryByText("Loading usage...")).not.toBeInTheDocument();
});

test("keeps the main popover shell when the first summary request fails", async () => {
  invokeMock.mockRejectedValueOnce(new Error("offline"));

  render(<App />);

  expect(await screen.findByText("Codex active")).toBeInTheDocument();
  expect(screen.getByText("-- tokens")).toBeInTheDocument();
  expect(screen.queryByText("68%")).not.toBeInTheDocument();
  expect(screen.queryByText("Unable to load usage")).not.toBeInTheDocument();
});

test("falls back to dev mock content when previewing without the Tauri runtime", async () => {
  delete (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;

  render(<App />);

  expect(await screen.findByText("mock-project-10")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "View remaining 7 sessions" })).toHaveTextContent(
    "Remaining 7",
  );
  expect(commandCallCount("get_app_summary")).toBe(0);
});

test("renders waiting badge from app summary command", async () => {
  render(<App />);

  expect(await screen.findByText("Waiting for input")).toBeInTheDocument();
  expect(screen.getByText("Codex")).toBeInTheDocument();
  expect(document.querySelector(".agentIcon img")).toBeInTheDocument();
});

test("offers one-click setup when Codex hooks or notifications are not ready", async () => {
  invokeMock.mockImplementation(async (command?: string, args?: unknown) => {
    if (command === "get_setup_status") {
      return {
        codexHooksInstalled: false,
        notifications: {
          enabled: false,
          systemStatus: {
            authorizationStatus: "not_determined",
            alertSetting: "not_supported",
            notificationCenterSetting: "not_supported",
          },
        },
      };
    }
    if (command === "install_codex_hooks") {
      return {
        configPath: "/Users/test/.codex/hooks.json",
        hookPath: "/Users/test/.codex/hooks/harness-bar-codex-hook",
        enrichmentPath: "/Users/test/.codex/hooks/enrich-codex-hook.py",
      };
    }
    if (command === "set_notifications_enabled") {
      expect(args).toEqual({ enabled: true });
      return {
        enabled: true,
        systemStatus: {
          authorizationStatus: "authorized",
          alertSetting: "enabled",
          notificationCenterSetting: "enabled",
        },
      };
    }
    return summaryResponse;
  });

  render(<App />);

  fireEvent.click(await screen.findByRole("button", { name: "Set up Codex" }));

  await waitFor(() => {
    expect(invokeMock).toHaveBeenCalledWith("install_codex_hooks");
  });
  expect(invokeMock).toHaveBeenCalledWith("set_notifications_enabled", { enabled: true });
  expect(commandCallCount("get_setup_status")).toBeGreaterThanOrEqual(2);
});

test("uses remaining percent for quota progress bars", async () => {
  render(<App />);

  const fiveHourProgress = await screen.findByLabelText("5-hour remaining capacity");
  const weeklyProgress = screen.getByLabelText("Weekly remaining capacity");

  expect(fiveHourProgress).toHaveStyle({ "--percent": "32" });
  expect(weeklyProgress).toHaveStyle({ "--percent": "57" });
  expect(screen.getByText("5-hour")).toBeInTheDocument();
  expect(screen.queryByText("5H")).not.toBeInTheDocument();
  expect(screen.getByText("Weekly")).toBeInTheDocument();
  expect(screen.queryByText("5-hour limit")).not.toBeInTheDocument();
  expect(screen.queryByText("Weekly limit")).not.toBeInTheDocument();
  expect(screen.queryByRole("heading", { name: "Usage" })).not.toBeInTheDocument();
});

test("renders relative reset labels and weekly quota remaining", async () => {
  render(<App />);

  expect((await screen.findAllByText(/Resets/)).length).toBeGreaterThan(0);
  expect(screen.queryByText("2.0h / 5.0h this window")).not.toBeInTheDocument();
  const weeklyNote = screen.getByText((_, element) =>
    element?.classList.contains("weeklyNote") === true,
  );
  expect(weeklyNote).toHaveTextContent("Resets");
  expect(weeklyNote).not.toHaveTextContent("Weekly remaining");
  expect(weeklyNote).not.toHaveTextContent("57%");
  expect(screen.queryByText("UTC fallback should not render")).not.toBeInTheDocument();
});

test("renders floating reset detail tooltips for quota reset help", async () => {
  render(<App />);
  const fiveHourReset = new Date("2026-06-01T02:32:00Z").toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "numeric",
    minute: "2-digit",
  });
  const weeklyReset = new Date("2026-06-08T02:32:00Z").toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "numeric",
    minute: "2-digit",
  });

  expect(await screen.findByLabelText("5-hour reset details")).toBeInTheDocument();
  expect(screen.getByLabelText("Weekly reset details")).toBeInTheDocument();
  expect(screen.getByText(fiveHourReset)).toHaveClass("quotaTooltipBubble");
  expect(screen.getByText(weeklyReset)).toHaveClass("quotaTooltipBubble");
  expect(screen.queryByText(/quota resets/)).not.toBeInTheDocument();
});

test("renders weekly token activity as 24 hourly cells with sparse day labels", async () => {
  invokeMock.mockResolvedValueOnce({
    ...summaryResponse,
    weeklyUsage: [
      { day: "Mon", percent: 0, hourlyPercents: Array(24).fill(0), source: "estimated" },
      { day: "Tue", percent: 100, hourlyPercents: Array.from({ length: 24 }, (_, hour) => hour === 8 ? 100 : 0), source: "hook" },
      { day: "Wed", percent: 0, hourlyPercents: Array(24).fill(0), source: "estimated" },
      { day: "Thu", percent: 50, hourlyPercents: Array.from({ length: 24 }, (_, hour) => hour === 13 ? 50 : 0), source: "hook" },
      { day: "Fri", percent: 0, hourlyPercents: Array(24).fill(0), source: "estimated" },
      { day: "Sat", percent: 25, hourlyPercents: Array.from({ length: 24 }, (_, hour) => hour === 21 ? 25 : 0), source: "hook" },
      { day: "Sun", percent: 0, hourlyPercents: Array(24).fill(0), source: "estimated" },
    ],
  });

  render(<App />);

  expect(await screen.findByLabelText("Tue 08 token intensity")).toHaveClass("level4");
  expect(screen.getAllByLabelText(/token intensity/)).toHaveLength(168);
  expect(screen.getAllByText("5 sessions")).toHaveLength(1);
  expect(screen.getByText("Tue")).toBeInTheDocument();
  expect(screen.getByText("Thu")).toBeInTheDocument();
  expect(screen.getByText("Sat")).toBeInTheDocument();
  expect(screen.queryByText("Mon")).not.toBeInTheDocument();
  expect(screen.queryByText("Wed")).not.toBeInTheDocument();
  expect(screen.queryByText("Fri")).not.toBeInTheDocument();
  expect(screen.queryByText("Sun")).not.toBeInTheDocument();
});

test("renders Codex-only header without agent switching controls", async () => {
  render(<App />);

  expect(await screen.findByText("Codex")).toBeInTheDocument();
  expect(screen.queryByText("‹")).not.toBeInTheDocument();
  expect(screen.queryByText("›")).not.toBeInTheDocument();
  expect(screen.queryByLabelText("Add provider")).not.toBeInTheDocument();
});

test("renders plan model information and native-style application menu actions", async () => {
  render(<App />);

  expect(await screen.findByLabelText("Plan and model")).toHaveTextContent("ChatGPT Plus");
  expect(screen.getByLabelText("Plan and model")).toHaveTextContent("GPT-5.1-Codex");

  fireEvent.click(screen.getByRole("button", { name: "About Harness Bar" }));
  expect(await screen.findByRole("dialog", { name: "About Harness Bar" })).toBeInTheDocument();
  expect(screen.getByLabelText("Close about dialog").parentElement).toHaveClass("aboutHeader");
  expect(screen.getByRole("heading", { name: "About Harness Bar" })).toBeInTheDocument();
  expect(screen.getByRole("dialog", { name: "About Harness Bar" }).querySelector(".aboutApp img")).toBeInTheDocument();
  expect(screen.getByText("Monitor Codex usage, sessions, and intervention alerts from the macOS menu bar.")).toBeInTheDocument();
  fireEvent.click(screen.getByLabelText("Close about dialog"));

  fireEvent.click(screen.getByRole("button", { name: "Settings…" }));
  expect(await screen.findByRole("dialog", { name: "Settings" })).toBeInTheDocument();
  fireEvent.click(screen.getByLabelText("Close settings dialog"));

  fireEvent.keyDown(window, { key: "'", metaKey: true });
  expect(await screen.findByRole("dialog", { name: "Settings" })).toBeInTheDocument();
  fireEvent.click(screen.getByLabelText("Close settings dialog"));

  fireEvent.click(screen.getByRole("button", { name: "Quit Harness Bar ⌘Q" }));
  expect(invokeMock).toHaveBeenCalledWith("quit_harness_bar");
});

test("closes about and settings dialogs when clicking outside them", async () => {
  render(<App />);

  fireEvent.click(await screen.findByRole("button", { name: "About Harness Bar" }));
  const aboutDialog = await screen.findByRole("dialog", { name: "About Harness Bar" });
  fireEvent.click(aboutDialog);
  expect(screen.getByRole("dialog", { name: "About Harness Bar" })).toBeInTheDocument();
  fireEvent.click(screen.getByLabelText("About modal backdrop"));
  expect(screen.queryByRole("dialog", { name: "About Harness Bar" })).not.toBeInTheDocument();

  fireEvent.click(screen.getByRole("button", { name: "Settings…" }));
  const settingsDialog = await screen.findByRole("dialog", { name: "Settings" });
  fireEvent.click(settingsDialog);
  expect(screen.getByRole("dialog", { name: "Settings" })).toBeInTheDocument();
  fireEvent.click(screen.getByLabelText("Settings modal backdrop"));
  expect(screen.queryByRole("dialog", { name: "Settings" })).not.toBeInTheDocument();
});

test("closes modal state when the popover is hidden by clicking outside the window", async () => {
  render(<App />);

  fireEvent.click(await screen.findByRole("button", { name: "Settings…" }));
  expect(await screen.findByRole("dialog", { name: "Settings" })).toBeInTheDocument();
  await waitFor(() => expect(visibilityHandlers).toHaveLength(1));

  await act(async () => {
    visibilityHandlers[0]({ payload: false });
  });

  expect(screen.queryByRole("dialog", { name: "Settings" })).not.toBeInTheDocument();

  await act(async () => {
    visibilityHandlers[0]({ payload: true });
  });

  expect(screen.queryByRole("dialog", { name: "Settings" })).not.toBeInTheDocument();
});

test("settings renders notification toggle from backend preference", async () => {
  invokeMock.mockImplementation(async (command?: string) => {
    if (command === "get_notification_preferences") {
      return {
        enabled: true,
        systemStatus: {
          authorizationStatus: "authorized",
          alertSetting: "enabled",
          notificationCenterSetting: "enabled",
        },
      };
    }
    return summaryResponse;
  });

  render(<App />);

  fireEvent.click(await screen.findByRole("button", { name: "Settings…" }));
  const toggle = await screen.findByRole("switch", { name: "Notifications" });

  expect(toggle).toBeChecked();
  expect(invokeMock).toHaveBeenCalledWith("get_notification_preferences");
});

test("settings shows configurable hook status without provider information", async () => {
  render(<App />);

  fireEvent.click(await screen.findByRole("button", { name: "Settings…" }));

  expect(await screen.findByRole("dialog", { name: "Settings" })).toBeInTheDocument();
  expect(screen.getByText("Codex hooks")).toBeInTheDocument();
  expect(screen.getByText("Capture Codex activity for usage and alerts.")).toBeInTheDocument();
  expect(screen.getByLabelText("Codex hooks installed")).toBeInTheDocument();
  expect(screen.queryByText("Installed")).not.toBeInTheDocument();
  expect(screen.queryByText("Not installed")).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Uninstall Codex hooks" })).toBeInTheDocument();
  expect(screen.getByText("Show intervention and completion alerts.")).toBeInTheDocument();
  expect(screen.getByRole("switch", { name: "Notifications" })).toBeInTheDocument();
  expect(screen.queryByText("Provider")).not.toBeInTheDocument();
});

test("settings uninstalls codex hooks and refreshes setup status", async () => {
  let hooksInstalled = true;
  invokeMock.mockImplementation(async (command?: string) => {
    if (command === "get_setup_status") {
      return {
        ...setupStatusResponse,
        codexHooksInstalled: hooksInstalled,
      };
    }
    if (command === "get_notification_preferences") {
      return setupStatusResponse.notifications;
    }
    if (command === "uninstall_codex_hooks") {
      hooksInstalled = false;
      return {
        configPath: "/Users/test/.codex/hooks.json",
        hookPath: "/Users/test/.codex/hooks/harness-bar-codex-hook",
        enrichmentPath: "/Users/test/.codex/hooks/enrich-codex-hook.py",
      };
    }
    return summaryResponse;
  });

  render(<App />);

  fireEvent.click(await screen.findByRole("button", { name: "Settings…" }));
  fireEvent.click(await screen.findByRole("button", { name: "Uninstall Codex hooks" }));
  expect(invokeMock).not.toHaveBeenCalledWith("uninstall_codex_hooks");
  expect(screen.getByRole("button", { name: "Confirm uninstall Codex hooks" })).toBeInTheDocument();

  fireEvent.click(screen.getByRole("button", { name: "Confirm uninstall Codex hooks" }));

  await waitFor(() => {
    expect(invokeMock).toHaveBeenCalledWith("uninstall_codex_hooks");
  });
  expect(await screen.findByLabelText("Codex hooks not installed")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Install Codex hooks" })).toBeInTheDocument();
});

test("settings installs codex hooks and refreshes setup status", async () => {
  let hooksInstalled = false;
  invokeMock.mockImplementation(async (command?: string) => {
    if (command === "get_setup_status") {
      return {
        ...setupStatusResponse,
        codexHooksInstalled: hooksInstalled,
      };
    }
    if (command === "get_notification_preferences") {
      return setupStatusResponse.notifications;
    }
    if (command === "install_codex_hooks") {
      hooksInstalled = true;
      return {
        configPath: "/Users/test/.codex/hooks.json",
        hookPath: "/Users/test/.codex/hooks/harness-bar-codex-hook",
        enrichmentPath: "/Users/test/.codex/hooks/enrich-codex-hook.py",
      };
    }
    return summaryResponse;
  });

  render(<App />);

  fireEvent.click(await screen.findByRole("button", { name: "Settings…" }));
  fireEvent.click(await screen.findByRole("button", { name: "Install Codex hooks" }));

  await waitFor(() => {
    expect(invokeMock).toHaveBeenCalledWith("install_codex_hooks");
  });
  expect(await screen.findByLabelText("Codex hooks installed")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Uninstall Codex hooks" })).toBeInTheDocument();
});

test("settings notification toggle returns off when enable is rejected", async () => {
  invokeMock.mockImplementation(async (command?: string, args?: unknown) => {
    if (command === "get_notification_preferences") {
      return {
        enabled: false,
        systemStatus: {
          authorizationStatus: "not_determined",
          alertSetting: "not_supported",
          notificationCenterSetting: "not_supported",
        },
      };
    }
    if (command === "set_notifications_enabled") {
      expect(args).toEqual({ enabled: true });
      return {
        enabled: false,
        systemStatus: {
          authorizationStatus: "denied",
          alertSetting: "disabled",
          notificationCenterSetting: "disabled",
        },
      };
    }
    return summaryResponse;
  });

  render(<App />);

  fireEvent.click(await screen.findByRole("button", { name: "Settings…" }));
  const toggle = await screen.findByRole("switch", { name: "Notifications" });
  fireEvent.click(toggle);

  await waitFor(() => expect(toggle).not.toBeChecked());
  expect(screen.queryByText(/System Settings/i)).not.toBeInTheDocument();
});

test("refreshes immediately on show and every minute while visible", async () => {
  vi.useFakeTimers();
  render(<App />);

  await act(async () => {
    await Promise.resolve();
  });
  expect(commandCallCount("get_app_summary")).toBe(1);
  expect(visibilityHandlers).toHaveLength(1);

  await act(async () => {
    visibilityHandlers[0]({ payload: true });
  });
  expect(commandCallCount("get_app_summary")).toBe(2);

  await act(async () => {
    vi.advanceTimersByTime(60_000);
  });
  expect(commandCallCount("get_app_summary")).toBe(3);

  await act(async () => {
    visibilityHandlers[0]({ payload: false });
    vi.advanceTimersByTime(60_000);
  });
  expect(commandCallCount("get_app_summary")).toBe(3);
});

test("refreshes when the popover window receives focus even if visibility event is missed", async () => {
  render(<App />);

  expect(await screen.findByText("No active sessions")).toBeInTheDocument();
  expect(commandCallCount("get_app_summary")).toBe(1);

  invokeMock.mockResolvedValueOnce({
    ...summaryResponse,
    sessionSummaries: [
      {
        sessionId: "new-session-123",
        workspace: "/tmp/new-terminal-project",
        startedAt: "2026-06-10T10:00:00Z",
        endedAt: null,
        latestEventAt: "2026-06-10T10:01:00Z",
        activeSeconds: 60,
        taskCount: 1,
        tokenCount: 1234,
        status: "active",
        hasIntervention: false,
      },
    ],
  });

  await act(async () => {
    window.dispatchEvent(new Event("focus"));
  });

  expect(await screen.findByText("new-terminal-project")).toBeInTheDocument();
  expect(commandCallCount("get_app_summary")).toBe(2);
});

test("keeps the click-to-show refresh when an older summary request finishes later", async () => {
  const pendingSummaryRequests: Array<(summary: AppSummary) => void> = [];
  const initialSummary = {
    ...summaryResponse,
    provider: {
      ...summaryResponse.provider,
      usagePercent: 80,
      fiveHourUsagePercent: 80,
    },
  };
  const showSummary = {
    ...summaryResponse,
    provider: {
      ...summaryResponse.provider,
      usagePercent: 10,
      fiveHourUsagePercent: 10,
    },
  };
  invokeMock.mockImplementation(async (command?: string) => {
    if (command === "get_app_summary") {
      return new Promise<AppSummary>((resolve) => {
        pendingSummaryRequests.push(resolve);
      });
    }
    return summaryResponse;
  });

  render(<App />);
  await waitFor(() => expect(visibilityHandlers).toHaveLength(1));
  await waitFor(() => expect(pendingSummaryRequests.length).toBeGreaterThanOrEqual(1));
  const requestCountBeforeShow = pendingSummaryRequests.length;

  await act(async () => {
    visibilityHandlers[0]({ payload: true });
  });
  await waitFor(() => expect(pendingSummaryRequests.length).toBeGreaterThan(requestCountBeforeShow));
  const oldRequests = pendingSummaryRequests.slice(0, -1);
  const showRequest = pendingSummaryRequests[pendingSummaryRequests.length - 1];

  await act(async () => {
    showRequest(showSummary);
  });
  expect(await screen.findByText("90%")).toBeInTheDocument();

  await act(async () => {
    oldRequests.forEach((resolve) => resolve(initialSummary));
  });

  expect(screen.getByText("90%")).toBeInTheDocument();
  expect(screen.queryByText("20%")).not.toBeInTheDocument();
});

test("keeps the previous summary when a refresh fails", async () => {
  invokeMock.mockResolvedValueOnce(summaryResponse).mockRejectedValueOnce(new Error("offline"));
  render(<App />);

  expect(await screen.findByText("Waiting for input")).toBeInTheDocument();
  await waitFor(() => expect(visibilityHandlers).toHaveLength(1));

  await act(async () => {
    visibilityHandlers[0]({ payload: true });
  });

  expect(screen.getByText("Waiting for input")).toBeInTheDocument();
});

test("refreshes visible popover when a hook updates the summary", async () => {
  vi.useFakeTimers();
  render(<App />);

  await act(async () => {
    await Promise.resolve();
  });
  expect(commandCallCount("get_app_summary")).toBe(1);
  expect(visibilityHandlers).toHaveLength(1);
  expect(summaryUpdatedHandlers).toHaveLength(1);

  await act(async () => {
    visibilityHandlers[0]({ payload: true });
    summaryUpdatedHandlers[0]({ payload: true });
    summaryUpdatedHandlers[0]({ payload: true });
  });
  expect(commandCallCount("get_app_summary")).toBe(2);

  await act(async () => {
    vi.advanceTimersByTime(250);
  });
  expect(commandCallCount("get_app_summary")).toBe(3);
});

test("does not resize the popover after it becomes visible", async () => {
  render(<App />);

  await waitFor(() => expect(visibilityHandlers).toHaveLength(1));
  await act(async () => {
    visibilityHandlers[0]({ payload: true });
  });

  expect(commandCallCount("resize_popover_height")).toBe(0);
});

test("does not resize when initial summary content arrives after the popover is visible", async () => {
  let resolveSummary!: (summary: AppSummary) => void;
  const summaryPromise = new Promise<AppSummary>((resolve) => {
    resolveSummary = resolve;
  });
  invokeMock.mockImplementation(async (command?: string) => {
    if (command === "get_app_summary") {
      return summaryPromise;
    }
    return summaryResponse;
  });

  render(<App />);
  await waitFor(() => expect(visibilityHandlers).toHaveLength(1));

  await act(async () => {
    visibilityHandlers[0]({ payload: true });
  });
  expect(commandCallCount("resize_popover_height")).toBe(0);

  await act(async () => {
    resolveSummary(summaryResponse);
    await summaryPromise;
  });

  expect(await screen.findByText("Waiting for input")).toBeInTheDocument();
  expect(commandCallCount("resize_popover_height")).toBe(0);
});

test("opens recent activity overlay window by clicking the remaining row", async () => {
  invokeMock.mockResolvedValueOnce({
    ...summaryResponse,
    recentActivity: [
      { id: "a1", title: "Activity one", kind: "code", occurredLabel: "1m ago", sessionLabel: "019e6df4" },
      { id: "a2", title: "Activity two", kind: "success", occurredLabel: "2m ago", sessionLabel: "019e6df4" },
      { id: "a3", title: "Activity three", kind: "warning", occurredLabel: "3m ago", sessionLabel: "019e6df4" },
      { id: "a4", title: "Activity four", kind: "review", occurredLabel: "4m ago", sessionLabel: "019e6df4" },
      { id: "a5", title: "Activity five", kind: "code", occurredLabel: "5m ago", sessionLabel: "019e6df4" },
      { id: "a6", title: "Activity six", kind: "success", occurredLabel: "6m ago", sessionLabel: null },
    ],
  });
  render(<App />);

  expect(await screen.findByText("Activity three")).toBeInTheDocument();
  expect(screen.queryByText("Activity four")).not.toBeInTheDocument();

  const trigger = screen.getByRole("button", { name: "View remaining 3 activities" });
  expect(trigger).toHaveTextContent("Remaining 3");
  expect(trigger).toHaveTextContent("View >");

  fireEvent.mouseEnter(trigger);
  expect(commandCallCount("show_overflow_overlay")).toBe(0);

  fireEvent.click(trigger);

  expect(invokeMock).toHaveBeenCalledWith(
    "show_overflow_overlay",
    expect.objectContaining({ kind: "activity", anchorY: expect.any(Number), itemCount: 3 }),
  );
  expect(screen.getByTestId("activity-list")).not.toHaveClass("expanded");
  expect(screen.queryByText("Activity four")).not.toBeInTheDocument();
});

test("renders recent activity in the overlay window route", async () => {
  window.history.pushState({}, "", "/?overlay=activity");
  invokeMock.mockImplementation(async (command?: string, args?: unknown) => {
    if (command === "get_recent_activity_page") {
      expect(args).toEqual({ offset: 3, limit: 20 });
      return {
        items: [
          { id: "a4", title: "Activity four", kind: "review", occurredLabel: "4m ago", sessionLabel: "019e6df4" },
          { id: "a5", title: "Activity five", kind: "code", occurredLabel: "5m ago", sessionLabel: "019e6df4" },
          { id: "a6", title: "Activity six", kind: "success", occurredLabel: "6m ago", sessionLabel: null },
        ],
        nextOffset: null,
      };
    }
    return summaryResponse;
  });

  render(<App />);

  const overlay = await screen.findByRole("main");
  expect(overlay).toHaveClass("overlayWindow");
  expect(overlay).toHaveTextContent("Activity four");
  expect(overlay).toHaveTextContent("Activity five");
  expect(overlay).toHaveTextContent("Activity six");
  expect(overlay).toHaveTextContent("global");
  expect(overlay).not.toHaveTextContent("Activity one");
  expect(commandCallCount("get_app_summary")).toBe(0);
  expect(commandCallCount("get_recent_activity_page")).toBe(1);
});

test("recent activity overlay loads the next page when scrolled near the bottom", async () => {
  window.history.pushState({}, "", "/?overlay=activity");
  let resolveSecondPage!: (page: unknown) => void;
  const secondPage = new Promise((resolve) => {
    resolveSecondPage = resolve;
  });
  invokeMock.mockImplementation(async (command?: string, args?: unknown) => {
    if (command === "get_recent_activity_page") {
      if ((args as { offset?: number }).offset === 3) {
        return {
          items: [
            { id: "a4", title: "Activity four", kind: "review", occurredLabel: "4m ago", sessionLabel: "019e6df4" },
            { id: "a5", title: "Activity five", kind: "code", occurredLabel: "5m ago", sessionLabel: "019e6df4" },
          ],
          nextOffset: 5,
        };
      }
      expect(args).toEqual({ offset: 5, limit: 20 });
      return secondPage;
    }
    return summaryResponse;
  });

  render(<App />);

  const overlay = await screen.findByRole("main");
  expect(overlay).toHaveTextContent("Activity four");
  Object.defineProperty(overlay, "scrollTop", { configurable: true, value: 600 });
  Object.defineProperty(overlay, "clientHeight", { configurable: true, value: 100 });
  Object.defineProperty(overlay, "scrollHeight", { configurable: true, value: 650 });

  fireEvent.scroll(overlay);

  expect(await screen.findByText("Loading more activity")).toBeInTheDocument();
  await act(async () => {
    resolveSecondPage({
      items: [
        { id: "a6", title: "Activity six", kind: "success", occurredLabel: "6m ago", sessionLabel: null },
      ],
      nextOffset: null,
    });
    await secondPage;
  });

  expect(await screen.findByText("Activity six")).toBeInTheDocument();
  expect(commandCallCount("get_recent_activity_page")).toBe(2);
});

test("shows waiting first and caps visible sessions at three rows", async () => {
  invokeMock.mockResolvedValueOnce({
    ...summaryResponse,
    sessionSummaries: [
      {
        sessionId: "019e6df4-25f0-77c3-9de1-42a1a4d1bad9",
        workspace: "/tmp/alpha",
        startedAt: "2026-06-01T02:32:00Z",
        endedAt: null,
        latestEventAt: "2026-06-01T02:36:00Z",
        activeSeconds: 120,
        taskCount: 1,
        tokenCount: 2_500,
        status: "active",
        hasIntervention: false,
      },
      {
        sessionId: "8dc8b75a-0183-4edf-8227-df6b1878a1af",
        workspace: "/tmp/beta",
        startedAt: "2026-06-01T02:33:00Z",
        endedAt: null,
        latestEventAt: "2026-06-01T02:33:30Z",
        activeSeconds: 180,
        taskCount: 2,
        tokenCount: 10,
        status: "active",
        hasIntervention: false,
      },
      {
        sessionId: "59ab1337-f408-48ec-b66e-887ab297ac39",
        workspace: "/tmp/gamma",
        startedAt: "2026-06-01T02:34:00Z",
        endedAt: null,
        latestEventAt: "2026-06-01T02:34:30Z",
        activeSeconds: 240,
        taskCount: 3,
        tokenCount: 10_000_000,
        status: "active",
        hasIntervention: false,
      },
      {
        sessionId: "ended-session",
        workspace: "/tmp/ended",
        startedAt: "2026-06-01T02:30:00Z",
        endedAt: "2026-06-01T02:31:00Z",
        latestEventAt: "2026-06-01T02:31:00Z",
        activeSeconds: 60,
        taskCount: 1,
        tokenCount: null,
        status: "ended",
        hasIntervention: false,
      },
      {
        sessionId: "waiting-session",
        workspace: "/tmp/waiting",
        startedAt: "2026-06-01T02:35:00Z",
        endedAt: null,
        latestEventAt: "2026-06-01T02:35:30Z",
        activeSeconds: 60,
        taskCount: 1,
        tokenCount: null,
        status: "waiting",
        hasIntervention: true,
      },
    ],
  });

  render(<App />);

  expect(await screen.findByText("waiting")).toBeInTheDocument();
  expect(screen.getByText("alpha")).toBeInTheDocument();
  expect(screen.getByText("gamma")).toBeInTheDocument();
  expect(screen.queryByText("beta")).not.toBeInTheDocument();
  expect(screen.queryByText("ended")).not.toBeInTheDocument();
  expect(screen.queryByText("needs input")).not.toBeInTheDocument();
  expect(screen.getByText("019e6df4")).toBeInTheDocument();
  expect(screen.queryByText("8dc8b75a")).not.toBeInTheDocument();
  expect(screen.getByText("59ab1337")).toBeInTheDocument();
  expect(screen.getByText("waiting-")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /waiting/ })).toHaveTextContent(/^waitingwaiting-/);
  expect(screen.getByRole("button", { name: /alpha/ })).toHaveTextContent(/^alpha019e6df4/);
  expect(screen.getByRole("button", { name: /alpha/ }).lastElementChild).toHaveClass("sessionStatusDot");
  expect(screen.getByRole("button", { name: "View remaining 1 sessions" })).toHaveTextContent("Remaining 1");
  expect(screen.getByRole("button", { name: "View remaining 1 sessions" })).toHaveTextContent("View >");
  expect(screen.queryByText("4 sessions")).not.toBeInTheDocument();
  expect(
    screen.getByText((_, element) =>
      element?.classList.contains("sessionTokens") === true &&
      element.textContent === "2.5K",
    ),
  ).toBeInTheDocument();
  expect(
    screen.getByText((_, element) =>
      element?.classList.contains("sessionTokens") === true &&
      element.textContent === "10M",
    ),
  ).toBeInTheDocument();
  expect(screen.getByLabelText("waiting status")).toHaveClass("waiting");
  expect(screen.getAllByLabelText("active status")).toHaveLength(2);
  expect(screen.getByTestId("session-list")).toHaveClass("scrollable");
});

test("opens remaining sessions overlay window on overflow footer click", async () => {
  invokeMock.mockResolvedValueOnce({
    ...summaryResponse,
    sessionSummaries: [
      ...Array.from({ length: 5 }, (_, index) => ({
        sessionId: `session-${index + 1}`,
        workspace: `/tmp/project-${index + 1}`,
        startedAt: `2026-06-01T02:3${index}:00Z`,
        endedAt: null,
        latestEventAt: `2026-06-01T02:4${index}:00Z`,
        activeSeconds: 120 + index,
        taskCount: 1,
        tokenCount: 1000 * (index + 1),
        status: "active",
        hasIntervention: false,
      })),
    ],
  });

  render(<App />);

  const trigger = await screen.findByRole("button", { name: "View remaining 2 sessions" });

  fireEvent.click(trigger);

  expect(invokeMock).toHaveBeenCalledWith(
    "show_overflow_overlay",
    expect.objectContaining({ kind: "sessions", anchorY: expect.any(Number), itemCount: 2 }),
  );
  expect(screen.queryByText("project-2")).not.toBeInTheDocument();
  expect(screen.queryByText("project-1")).not.toBeInTheDocument();
});

test("opens remaining sessions overlay by click and hides it from keyboard", async () => {
  invokeMock.mockResolvedValue({
    ...summaryResponse,
    sessionSummaries: Array.from({ length: 4 }, (_, index) => ({
      sessionId: `keyboard-session-${index + 1}`,
      workspace: `/tmp/keyboard-${index + 1}`,
      startedAt: `2026-06-01T02:3${index}:00Z`,
      endedAt: null,
      latestEventAt: `2026-06-01T02:4${index}:00Z`,
      activeSeconds: 120 + index,
      taskCount: 1,
      tokenCount: 1000 * (index + 1),
      status: "active",
      hasIntervention: false,
    })),
  });

  render(<App />);

  const trigger = await screen.findByRole("button", { name: "View remaining 1 sessions" });

  fireEvent.click(trigger);
  expect(invokeMock).toHaveBeenCalledWith(
    "show_overflow_overlay",
    expect.objectContaining({ kind: "sessions", anchorY: expect.any(Number), itemCount: 1 }),
  );

  fireEvent.keyDown(trigger, { key: "Escape" });
  expect(invokeMock).toHaveBeenCalledWith("hide_overflow_overlay");
});

test("renders and activates sessions from the overlay window route", async () => {
  window.history.pushState({}, "", "/?overlay=sessions");
  (invokeMock as unknown as { mockImplementation: (fn: (command?: string) => Promise<unknown>) => void })
    .mockImplementation(async (command?: string) => {
      if (command === "get_app_summary") {
        return {
          ...summaryResponse,
          sessionSummaries: Array.from({ length: 4 }, (_, index) => ({
            sessionId: `panel-session-${index + 1}`,
            workspace: `/tmp/panel-${index + 1}`,
            startedAt: `2026-06-01T02:3${index}:00Z`,
            endedAt: null,
            latestEventAt: `2026-06-01T02:4${index}:00Z`,
            activeSeconds: index === 0 ? 3600 : 120 + index,
            taskCount: 1,
            tokenCount: index === 0 ? 1_200_000 : null,
            status: "active",
            hasIntervention: false,
          })),
        };
      }
      if (command === "activate_agent_session") {
        return {
          outcome: "fallback_opened_app",
          message: "Terminal not found; opened Ghostty.",
        };
      }
      return summaryResponse;
    });

  render(<App />);

  const firstSession = await screen.findByRole("button", { name: /panel-1/ });
  expect(firstSession).toHaveTextContent("panel-1");
  expect(firstSession).toHaveTextContent("panel-se");
  expect(firstSession).not.toHaveTextContent("1.2M");
  expect(firstSession).not.toHaveTextContent("1.0h");

  fireEvent.click(firstSession);

  await waitFor(() => {
    expect(invokeMock.mock.calls.slice(-2)).toEqual([
      ["hide_popover"],
      ["activate_agent_session", { sessionId: "panel-session-1" }],
    ]);
  });
});

test("sessions overlay route supports scroll cap", async () => {
  window.history.pushState({}, "", "/?overlay=sessions");
  invokeMock.mockResolvedValueOnce({
    ...summaryResponse,
    sessionSummaries: Array.from({ length: 14 }, (_, index) => ({
      sessionId: `many-session-${index + 1}`,
      workspace: `/tmp/many-${index + 1}`,
      startedAt: `2026-06-01T02:${String(index).padStart(2, "0")}:00Z`,
      endedAt: null,
      latestEventAt: `2026-06-01T03:${String(index).padStart(2, "0")}:00Z`,
      activeSeconds: 120 + index,
      taskCount: 1,
      tokenCount: null,
      status: "active",
      hasIntervention: false,
    })),
  });

  render(<App />);

  const overlay = await screen.findByRole("main");
  expect(overlay).toHaveClass("overlayWindow", "scrollable");
  expect(overlay).toHaveTextContent("many-11");
  expect(overlay).toHaveTextContent("many-1");
  expect(overlay).not.toHaveTextContent("many-14");
  fireEvent.keyDown(window, { key: "Escape" });
  expect(invokeMock).toHaveBeenCalledWith("hide_overflow_overlay");
});

test("renders ten sessions from the dev mock query parameter", async () => {
  window.history.pushState({}, "", "/?mockSessions=10");

  render(<App />);

  expect(await screen.findByText("mock-project-9")).toBeInTheDocument();
  expect(screen.getByText("mock-project-10")).toBeInTheDocument();
  expect(screen.getByText("mock-project-8")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "View remaining 7 sessions" })).toHaveTextContent(
    "Remaining 7",
  );
  expect(commandCallCount("get_app_summary")).toBe(0);

  fireEvent.click(screen.getByRole("button", { name: "View remaining 7 sessions" }));

  expect(invokeMock).toHaveBeenCalledWith(
    "show_overflow_overlay",
    expect.objectContaining({ kind: "sessions", anchorY: expect.any(Number), itemCount: 7 }),
  );
});

test("hides the popover before activating a session row", async () => {
  (invokeMock as unknown as { mockImplementation: (fn: (command?: string) => Promise<unknown>) => void })
    .mockImplementation(async (command?: string) => {
    if (command === "get_app_summary") {
      return {
        ...summaryResponse,
        sessionSummaries: [
          {
            sessionId: "session-clickable",
            workspace: "/tmp/clickable",
            startedAt: "2026-06-01T02:32:00Z",
            endedAt: null,
            latestEventAt: "2026-06-01T02:32:00Z",
            activeSeconds: 120,
            taskCount: 1,
            tokenCount: null,
            status: "active",
            hasIntervention: false,
          },
        ],
      };
    }
    if (command === "activate_agent_session") {
      return {
        outcome: "fallback_opened_app",
        message: "Terminal not found; opened Ghostty.",
      };
    }
    return summaryResponse;
    });
  render(<App />);

  const row = await screen.findByRole("button", { name: /clickable/ });
  expect(row.tagName).toBe("DIV");

  fireEvent.click(row);

  await waitFor(() => {
    expect(invokeMock.mock.calls.slice(-2)).toEqual([
      ["hide_popover"],
      ["activate_agent_session", { sessionId: "session-clickable" }],
    ]);
  });
  expect(
    await screen.findByText("Terminal not found; opened Ghostty."),
  ).toBeInTheDocument();

  invokeMock.mockClear();
  fireEvent.keyDown(row, { key: "Enter" });

  await waitFor(() => {
    expect(invokeMock.mock.calls).toEqual([
      ["hide_popover"],
      ["activate_agent_session", { sessionId: "session-clickable" }],
    ]);
  });
});
