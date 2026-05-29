export type ProviderStatus = "active" | "waiting" | "degraded" | "disconnected";
export type UsageSource = "official" | "status" | "hook" | "estimated";

export interface ProviderSummary {
  id: string;
  name: string;
  status: ProviderStatus;
  usagePercent: number | null;
  usageSource: UsageSource;
  resetLabel: string;
  fiveHourUsedSeconds: number;
  fiveHourLimitSeconds: number;
  fiveHourUsagePercent: number;
  weeklyUsedSeconds: number;
  currentSessionSeconds: number;
  sessionCountThisWeek: number;
  tasksThisWeek: number;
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
  source: UsageSource;
}

export interface ActivityItem {
  id: string;
  title: string;
  kind: "code" | "success" | "warning" | "review";
  occurredLabel: string;
}
