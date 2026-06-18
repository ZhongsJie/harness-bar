export type ProviderStatus = "active" | "waiting" | "degraded" | "disconnected";
export type UsageSource = "official" | "status" | "hook" | "estimated";

export interface ProviderSummary {
  id: string;
  name: string;
  status: ProviderStatus;
  usagePercent: number | null;
  usageSource: UsageSource;
  resetLabel: string;
  fiveHourResetAt: string | null;
  fiveHourUsedSeconds: number;
  fiveHourLimitSeconds: number;
  fiveHourUsagePercent: number;
  weeklyUsagePercent: number | null;
  weeklyResetAt: string | null;
  weeklyUsedSeconds: number;
  currentSessionSeconds: number;
  sessionCountThisWeek: number;
  tasksThisWeek: number;
  tokenCountThisWeek: number | null;
  activeSecondsThisWeek: number;
  interventionsThisWeek: number;
  averageTaskSeconds: number;
  planLabel: string;
  modelLabel: string;
  creditsLabel: string;
}

export interface DailyUsage {
  day: string;
  percent: number;
  hourlyPercents?: number[];
  source: UsageSource;
}

export interface ActivityItem {
  id: string;
  title: string;
  kind: "code" | "success" | "warning" | "review";
  occurredLabel: string;
  sessionLabel: string | null;
}

export interface ActivityPage {
  items: ActivityItem[];
  nextOffset: number | null;
}

export interface SessionSummary {
  sessionId: string;
  workspace: string | null;
  startedAt: string;
  endedAt: string | null;
  latestEventAt: string;
  activeSeconds: number;
  taskCount: number;
  tokenCount: number | null;
  status: string;
  hasIntervention: boolean;
}
