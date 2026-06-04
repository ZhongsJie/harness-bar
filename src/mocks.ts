import type { ActivityItem, DailyUsage, ProviderSummary } from "./types";

export const codexSummary: ProviderSummary = {
  id: "codex",
  name: "Codex",
  status: "active",
  usagePercent: 68,
  usageSource: "status",
  resetLabel: "Resets in 2d 14h",
  fiveHourResetAt: null,
  fiveHourUsedSeconds: 12240,
  fiveHourLimitSeconds: 18000,
  fiveHourUsagePercent: 68,
  weeklyUsagePercent: null,
  weeklyResetAt: null,
  weeklyUsedSeconds: 66960,
  currentSessionSeconds: 3180,
  sessionCountThisWeek: 9,
  tasksThisWeek: 42,
  tokenCountThisWeek: 125_000,
  activeSecondsThisWeek: 66960,
  interventionsThisWeek: 7,
  averageTaskSeconds: 1560,
  planLabel: "ChatGPT Plus",
  modelLabel: "GPT-5.1-Codex",
  creditsLabel: "available",
};

export const weeklyUsage: DailyUsage[] = [
  { day: "Mon", percent: 52, source: "status" },
  { day: "Tue", percent: 74, source: "hook" },
  { day: "Wed", percent: 88, source: "status" },
  { day: "Thu", percent: 72, source: "status" },
  { day: "Fri", percent: 62, source: "hook" },
  { day: "Sat", percent: 33, source: "estimated" },
  { day: "Sun", percent: 16, source: "estimated" }
];

export const recentActivity: ActivityItem[] = [
  { id: "a1", title: "Refactor auth flow", kind: "code", occurredLabel: "10m ago", sessionLabel: "019e6df4" },
  { id: "a2", title: "Run tests", kind: "success", occurredLabel: "25m ago", sessionLabel: "019e6df4" },
  { id: "a3", title: "Waiting for permission", kind: "warning", occurredLabel: "1h ago", sessionLabel: "019e6df4" },
  { id: "a4", title: "Review PR", kind: "review", occurredLabel: "2h ago", sessionLabel: null }
];
