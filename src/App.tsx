import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  AlertCircle,
  Bell,
  CheckCircle2,
  Code2,
  FileText,
  Power,
  Settings,
  X,
} from "lucide-react";
import { useCallback, useEffect, useRef, useState, type UIEvent } from "react";
import codexIconUrl from "./assets/codex-official-icon.png";
import harnessLogoUrl from "./assets/harness-logo-transparent.png";
import type { ActivityItem, ActivityPage, DailyUsage, ProviderSummary, SessionSummary } from "./types";

export interface AppSummary {
  provider: ProviderSummary;
  weeklyUsage: DailyUsage[];
  recentActivity: ActivityItem[];
  sessionSummaries: SessionSummary[];
}

interface ActivationResult {
  outcome: "opened_terminal" | "fallback_opened_app" | "fallback_harness_bar" | "failed";
  message: string;
}

interface NotificationSystemStatus {
  authorizationStatus: string;
  alertSetting: string;
  notificationCenterSetting: string;
}

interface NotificationPreferences {
  enabled: boolean;
  systemStatus: NotificationSystemStatus;
}

interface SetupStatus {
  codexHooksInstalled: boolean;
  notifications: NotificationPreferences;
}

type OverlayKind = "sessions" | "activity";

const USAGE_REFRESH_INTERVAL_MS = 60_000;
const HOOK_REFRESH_DEBOUNCE_MS = 250;
const ACTIVITY_PAGE_SIZE = 20;
const ACTIVITY_OVERLAY_INITIAL_OFFSET = 3;
const OVERLAY_SCROLL_THRESHOLD_PX = 48;
const DEV_PREVIEW_SESSION_COUNT = 10;
const EMPTY_WEEKLY_USAGE: DailyUsage[] = [
  { day: "Mon", percent: 0, hourlyPercents: Array(24).fill(0), source: "estimated" },
  { day: "Tue", percent: 0, hourlyPercents: Array(24).fill(0), source: "estimated" },
  { day: "Wed", percent: 0, hourlyPercents: Array(24).fill(0), source: "estimated" },
  { day: "Thu", percent: 0, hourlyPercents: Array(24).fill(0), source: "estimated" },
  { day: "Fri", percent: 0, hourlyPercents: Array(24).fill(0), source: "estimated" },
  { day: "Sat", percent: 0, hourlyPercents: Array(24).fill(0), source: "estimated" },
  { day: "Sun", percent: 0, hourlyPercents: Array(24).fill(0), source: "estimated" },
];
const EMPTY_APP_SUMMARY: AppSummary = {
  provider: {
    id: "codex",
    name: "Codex",
    status: "active",
    usagePercent: null,
    usageSource: "estimated",
    resetLabel: "Reset unknown",
    fiveHourResetAt: null,
    fiveHourUsedSeconds: 0,
    fiveHourLimitSeconds: 18_000,
    fiveHourUsagePercent: 0,
    weeklyUsagePercent: null,
    weeklyResetAt: null,
    weeklyUsedSeconds: 0,
    currentSessionSeconds: 0,
    sessionCountThisWeek: 0,
    tasksThisWeek: 0,
    tokenCountThisWeek: null,
    activeSecondsThisWeek: 0,
    interventionsThisWeek: 0,
    averageTaskSeconds: 0,
    planLabel: "Unknown",
    modelLabel: "Unknown",
    creditsLabel: "unknown",
  },
  weeklyUsage: EMPTY_WEEKLY_USAGE,
  recentActivity: [],
  sessionSummaries: [],
};
const HEATMAP_HOURS = Array.from({ length: 24 }, (_, hour) => hour);
const HEATMAP_DAY_LABELS = new Set(["Tue", "Thu", "Sat"]);

function devMockSessionCount(): number | null {
  if (!import.meta.env.DEV || typeof window === "undefined") return null;
  const value = new URLSearchParams(window.location.search).get("mockSessions");
  if (!value) return null;
  const count = Number.parseInt(value, 10);
  if (!Number.isFinite(count) || count <= 0) return null;
  return Math.min(count, 24);
}

function shouldUseDevPreviewMock(): boolean {
  return (
    import.meta.env.DEV &&
    typeof window !== "undefined" &&
    !("__TAURI_INTERNALS__" in window)
  );
}

function isTauriUnavailableError(error: unknown): boolean {
  if (!import.meta.env.DEV || typeof window === "undefined") return false;
  const message = error instanceof Error ? error.message : String(error);
  return message.includes("__TAURI_INTERNALS__") || message.includes("is not a function");
}

function buildDevMockSummary(sessionCount: number): AppSummary {
  const now = Date.now();
  return {
    provider: {
      id: "codex",
      name: "Codex",
      status: "waiting",
      usagePercent: 31,
      usageSource: "estimated",
      resetLabel: "Resets in 2h 12m",
      fiveHourResetAt: new Date(now + 2.2 * 60 * 60 * 1000).toISOString(),
      fiveHourUsedSeconds: 5_580,
      fiveHourLimitSeconds: 18_000,
      fiveHourUsagePercent: 31,
      weeklyUsagePercent: 42,
      weeklyResetAt: new Date(now + 4.6 * 24 * 60 * 60 * 1000).toISOString(),
      weeklyUsedSeconds: 42 * 60 * 60,
      currentSessionSeconds: 2_340,
      sessionCountThisWeek: sessionCount,
      tasksThisWeek: 0,
      tokenCountThisWeek: 182_400_000,
      activeSecondsThisWeek: 42 * 60 * 60,
      interventionsThisWeek: 2,
      averageTaskSeconds: 1_160,
      planLabel: "ChatGPT Plus",
      modelLabel: "GPT-5.1-Codex",
      creditsLabel: "mock",
    },
    weeklyUsage: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].map((day, index) => ({
      day,
      percent: 12 + index * 7,
      hourlyPercents: Array.from({ length: 24 }, (_, hour) =>
        Math.min(100, Math.max(0, (index + 1) * 8 + (hour % 6) * 7)),
      ),
      source: "estimated",
    })),
    recentActivity: Array.from({ length: 6 }, (_, index) => ({
      id: `mock-activity-${index + 1}`,
      title: index === 0 ? "Waiting for approval" : `Mock task ${index + 1} completed`,
      kind: index === 0 ? "warning" : "success",
      occurredLabel: `${index + 1}m ago`,
      sessionLabel: `mock-${String(index + 1).padStart(2, "0")}`,
    })),
    sessionSummaries: Array.from({ length: sessionCount }, (_, index) => {
      const newestFirst = sessionCount - index;
      const latestEventAt = new Date(now - index * 5 * 60 * 1000).toISOString();
      return {
        sessionId: `mock-session-${String(newestFirst).padStart(2, "0")}-abcdef`,
        workspace: `/tmp/mock-project-${newestFirst}`,
        startedAt: new Date(now - (index + 1) * 18 * 60 * 1000).toISOString(),
        endedAt: null,
        latestEventAt,
        activeSeconds: (index + 1) * 420,
        taskCount: 0,
        tokenCount: index % 3 === 0 ? 520_000_000 : (index + 1) * 1_250_000,
        status: index === 1 ? "waiting" : "active",
        hasIntervention: index === 1,
      };
    }),
  };
}

function formatHours(seconds: number): string {
  return `${(seconds / 3600).toFixed(1)}h`;
}

function formatMinutes(seconds: number): string {
  return `${Math.round(seconds / 60)}m`;
}

function formatDuration(seconds: number): string {
  if (seconds < 60) return `${seconds}s`;
  if (seconds < 3600) return formatMinutes(seconds);
  return formatHours(seconds);
}

function formatTokens(tokens: number | null): string {
  if (tokens === null) return "-- tokens";
  if (tokens >= 1_000_000) return `${(tokens / 1_000_000).toFixed(1)}M tokens`;
  if (tokens >= 1_000) return `${(tokens / 1_000).toFixed(1)}K tokens`;
  return `${tokens} tokens`;
}

function formatCompactTokens(tokens: number | null): string {
  if (tokens === null) return "--";
  if (tokens >= 1_000_000) return `${formatCompactUnit(tokens / 1_000_000)}M`;
  if (tokens >= 1_000) return `${formatCompactUnit(tokens / 1_000)}K`;
  return `${tokens}`;
}

function formatCompactUnit(value: number): string {
  const rounded = Math.round(value * 10) / 10;
  return Number.isInteger(rounded) ? `${rounded}` : rounded.toFixed(1);
}

function formatRelativeReset(resetAt: string | null, fallback: string): string {
  if (!resetAt) return fallback;
  const diffMs = new Date(resetAt).getTime() - Date.now();
  if (!Number.isFinite(diffMs) || diffMs <= 0) return "Resets soon";
  const totalMinutes = Math.max(1, Math.round(diffMs / 60_000));
  const days = Math.floor(totalMinutes / 1440);
  const hours = Math.floor((totalMinutes % 1440) / 60);
  const minutes = totalMinutes % 60;
  if (days > 0) return `Resets in ${days}d ${hours}h`;
  if (hours > 0) return `Resets in ${hours}h ${minutes}m`;
  return `Resets in ${minutes}m`;
}

function formatSpecificReset(resetAt: string | null): string {
  if (!resetAt) return "Reset time unknown";
  return new Date(resetAt).toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "numeric",
    minute: "2-digit",
  });
}

function remainingPercent(usedPercent: number): number {
  return Math.max(0, Math.min(100, Math.round((100 - usedPercent) * 10) / 10));
}

function statusLabel(status: ProviderSummary["status"]): string {
  if (status === "waiting") return "Waiting for input";
  if (status === "degraded") return "Codex degraded";
  if (status === "disconnected") return "Disconnected";
  return "Codex active";
}

function sessionWorkspaceLabel(workspace: string | null): string {
  if (!workspace) return "unknown";
  const parts = workspace.split("/");
  return parts[parts.length - 1] || workspace;
}

function shortSessionLabel(sessionId: string): string {
  return sessionId.slice(0, 8);
}

function sessionSortValue(session: SessionSummary): number {
  return new Date(session.latestEventAt || session.startedAt).getTime() || 0;
}

function heatmapLevel(percent: number): number {
  if (percent <= 8) return 0;
  if (percent <= 22) return 1;
  if (percent <= 42) return 2;
  if (percent <= 64) return 3;
  return 4;
}

function heatmapHourlyPercents(day: DailyUsage): number[] {
  if (day.hourlyPercents?.length === 24) return day.hourlyPercents;
  return HEATMAP_HOURS.map(() => day.percent);
}

function QuotaTooltip({
  label,
  message,
}: {
  label: string;
  message: string;
}) {
  return (
    <span className="quotaTooltip">
      <button aria-label={label} className="quotaTooltipTrigger" type="button">
        ?
      </button>
      <span className="quotaTooltipBubble" role="tooltip">
        {message}
      </span>
    </span>
  );
}

function SessionRow({
  session,
  onActivate,
}: {
  session: SessionSummary;
  onActivate: (sessionId: string) => void;
}) {
  return (
    <div
      aria-label={`Open ${sessionWorkspaceLabel(session.workspace)} Codex session`}
      className="sessionItem"
      onClick={() => onActivate(session.sessionId)}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onActivate(session.sessionId);
        }
      }}
      role="button"
      tabIndex={0}
      title="Open Codex session"
    >
      <span className="sessionIdentity">
        <span className="projectName">{sessionWorkspaceLabel(session.workspace)}</span>
        <span className="sessionId">{shortSessionLabel(session.sessionId)}</span>
      </span>
      <span className="sessionTokens">{formatCompactTokens(session.tokenCount)}</span>
      <span className="sessionDuration">{formatDuration(session.activeSeconds)}</span>
      <span
        aria-label={`${session.status} status`}
        className={`sessionStatusDot ${session.status}`}
      />
    </div>
  );
}

function OverlaySessionRow({
  session,
  onActivate,
}: {
  session: SessionSummary;
  onActivate: (sessionId: string) => void;
}) {
  return (
    <div
      aria-label={`Open ${sessionWorkspaceLabel(session.workspace)} Codex session`}
      className="overlaySessionItem"
      onClick={() => onActivate(session.sessionId)}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onActivate(session.sessionId);
        }
      }}
      role="button"
      tabIndex={0}
      title="Open Codex session"
    >
      <span className="projectName">{sessionWorkspaceLabel(session.workspace)}</span>
      <span className="sessionId">{shortSessionLabel(session.sessionId)}</span>
    </div>
  );
}

function ActivityRow({ item }: { item: ActivityItem }) {
  return (
    <div className="activityItem">
      <span className={`activityIcon ${item.kind}`}>
        {item.kind === "code" && <Code2 size={13} />}
        {item.kind === "success" && <CheckCircle2 size={13} />}
        {item.kind === "warning" && <AlertCircle size={13} />}
        {item.kind === "review" && <FileText size={13} />}
      </span>
      <span className="activityCopy">
        <strong>{item.title}</strong>
        <em>{item.sessionLabel ?? "global"}</em>
      </span>
      <span className="activityTime">{item.occurredLabel}</span>
    </div>
  );
}

function overlayKindFromLocation(): OverlayKind | null {
  if (typeof window === "undefined") return null;
  const value = new URLSearchParams(window.location.search).get("overlay");
  return value === "sessions" || value === "activity" ? value : null;
}

function loadSummary(): Promise<AppSummary> {
  const mockSessionCount = devMockSessionCount();
  if (mockSessionCount !== null || shouldUseDevPreviewMock()) {
    return Promise.resolve(
      buildDevMockSummary(mockSessionCount ?? DEV_PREVIEW_SESSION_COUNT),
    );
  }
  return invoke<AppSummary>("get_app_summary").catch((error) => {
    if (isTauriUnavailableError(error)) {
      return buildDevMockSummary(DEV_PREVIEW_SESSION_COUNT);
    }
    throw error;
  });
}

function loadRecentActivityPage(
  offset: number,
  limit: number = ACTIVITY_PAGE_SIZE,
): Promise<ActivityPage> {
  const mockSessionCount = devMockSessionCount();
  if (mockSessionCount !== null || shouldUseDevPreviewMock()) {
    const recentActivity = buildDevMockSummary(
      mockSessionCount ?? DEV_PREVIEW_SESSION_COUNT,
    ).recentActivity;
    const items = recentActivity.slice(offset, offset + limit);
    const nextOffset = offset + limit < recentActivity.length ? offset + limit : null;
    return Promise.resolve({ items, nextOffset });
  }
  return invoke<ActivityPage>("get_recent_activity_page", { offset, limit }).catch((error) => {
    if (isTauriUnavailableError(error)) {
      const recentActivity = buildDevMockSummary(DEV_PREVIEW_SESSION_COUNT).recentActivity;
      const items = recentActivity.slice(offset, offset + limit);
      const nextOffset = offset + limit < recentActivity.length ? offset + limit : null;
      return { items, nextOffset };
    }
    throw error;
  });
}

function loadSetupStatus(): Promise<SetupStatus> {
  if (shouldUseDevPreviewMock()) {
    return Promise.resolve({
      codexHooksInstalled: true,
      notifications: {
        enabled: true,
        systemStatus: {
          authorizationStatus: "authorized",
          alertSetting: "enabled",
          notificationCenterSetting: "enabled",
        },
      },
    });
  }
  return invoke<SetupStatus>("get_setup_status");
}

function OverlayLoadingRows({
  label,
  count = 4,
}: {
  label: string;
  count?: number;
}) {
  return (
    <div className="overlayLoading" role="status">
      <span>{label}</span>
      {Array.from({ length: count }, (_, index) => (
        <span className="overlaySkeletonRow" key={index}>
          <span className="overlaySkeletonIcon" />
          <span className="overlaySkeletonText" />
          <span className="overlaySkeletonMeta" />
        </span>
      ))}
    </div>
  );
}

function OverflowOverlayApp({ initialKind }: { initialKind: OverlayKind }) {
  const [kind, setKind] = useState<OverlayKind>(initialKind);
  const [summary, setSummary] = useState<AppSummary | null>(null);
  const [activityItems, setActivityItems] = useState<ActivityItem[]>([]);
  const [activityNextOffset, setActivityNextOffset] = useState<number | null>(
    initialKind === "activity" ? ACTIVITY_OVERLAY_INITIAL_OFFSET : null,
  );
  const [isActivityLoading, setIsActivityLoading] = useState(initialKind === "activity");
  const [activityLoadError, setActivityLoadError] = useState<string | null>(null);
  const [activationMessage, setActivationMessage] = useState<string | null>(null);
  const activityLoadOffset = useRef<number | null>(null);
  const activateSession = useCallback(async (sessionId: string) => {
    setActivationMessage(null);
    await invoke("hide_popover");
    const result = await invoke<ActivationResult>("activate_agent_session", { sessionId });
    if (result.outcome === "opened_terminal") {
      setActivationMessage(null);
    } else {
      setActivationMessage(result.message);
    }
  }, []);

  const loadActivityPage = useCallback(async (offset: number, reset = false) => {
    if (activityLoadOffset.current === offset) return;
    activityLoadOffset.current = offset;
    setIsActivityLoading(true);
    setActivityLoadError(null);
    try {
      const page = await loadRecentActivityPage(offset);
      setActivityItems((currentItems) =>
        reset ? page.items : [...currentItems, ...page.items],
      );
      setActivityNextOffset(page.nextOffset);
    } catch {
      setActivityLoadError("Unable to load recent activity");
    } finally {
      activityLoadOffset.current = null;
      setIsActivityLoading(false);
    }
  }, []);

  useEffect(() => {
    if (kind !== "sessions" || summary !== null) return;
    void loadSummary().then(setSummary);
  }, [kind, summary]);

  useEffect(() => {
    if (kind !== "activity") return;
    setActivityItems([]);
    setActivityNextOffset(ACTIVITY_OVERLAY_INITIAL_OFFSET);
    void loadActivityPage(ACTIVITY_OVERLAY_INITIAL_OFFSET, true);
  }, [kind, loadActivityPage]);

  useEffect(() => {
    const updateKind = (event: Event) => {
      const nextKind = (event as CustomEvent<OverlayKind>).detail;
      if (nextKind === "sessions" || nextKind === "activity") {
        setKind(nextKind);
      }
    };
    window.addEventListener("harness-bar-overlay-kind", updateKind);
    return () => window.removeEventListener("harness-bar-overlay-kind", updateKind);
  }, []);

  useEffect(() => {
    const closeOnEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        void invoke("hide_overflow_overlay");
      }
    };
    window.addEventListener("keydown", closeOnEscape);
    return () => window.removeEventListener("keydown", closeOnEscape);
  }, []);

  const handleActivityScroll = useCallback(
    (event: UIEvent<HTMLElement>) => {
      if (kind !== "activity" || isActivityLoading || activityNextOffset === null) return;
      const target = event.currentTarget;
      const remaining = target.scrollHeight - target.scrollTop - target.clientHeight;
      if (remaining <= OVERLAY_SCROLL_THRESHOLD_PX) {
        void loadActivityPage(activityNextOffset);
      }
    },
    [activityNextOffset, isActivityLoading, kind, loadActivityPage],
  );

  if (kind === "activity") {
    const isScrollable = activityItems.length > 10 || activityNextOffset !== null;
    return (
      <main
        aria-busy={isActivityLoading}
        className={`overlayWindow ${isScrollable ? "scrollable" : ""}`}
        onScroll={handleActivityScroll}
      >
        {activityItems.map((item) => (
          <ActivityRow item={item} key={item.id} />
        ))}
        {isActivityLoading && (
          <OverlayLoadingRows
            count={activityItems.length > 0 ? 2 : 5}
            label={activityItems.length > 0 ? "Loading more activity" : "Loading activity"}
          />
        )}
        {!isActivityLoading && activityItems.length === 0 && !activityLoadError && (
          <p className="overlayEmpty">No recent activity this week</p>
        )}
        {activityLoadError && (
          <p className="overlayError" role="status">
            {activityLoadError}
          </p>
        )}
        {!isActivityLoading && activityItems.length > 0 && activityNextOffset === null && (
          <p className="overlayEnd">End of week activity</p>
        )}
      </main>
    );
  }

  if (summary === null) {
    return (
      <main aria-busy="true" className="overlayWindow">
        <OverlayLoadingRows label="Loading sessions" />
      </main>
    );
  }

  const liveSessionSummaries = summary.sessionSummaries
    .filter((session) => session.status === "active" || session.status === "waiting")
    .sort((left, right) => {
      if (left.status !== right.status) {
        return left.status === "waiting" ? -1 : 1;
      }
      return sessionSortValue(right) - sessionSortValue(left);
    });
  const overflowSessionSummaries = liveSessionSummaries.slice(3);
  const isScrollable = overflowSessionSummaries.length > 10;

  return (
    <main className={`overlayWindow ${isScrollable ? "scrollable" : ""}`}>
      {kind === "sessions" &&
        overflowSessionSummaries.map((session) => (
          <OverlaySessionRow
            key={session.sessionId}
            session={session}
            onActivate={(sessionId) => void activateSession(sessionId)}
          />
        ))}
      {activationMessage && (
        <p className="activationNotice" role="status">
          {activationMessage}
        </p>
      )}
    </main>
  );
}

export function App() {
  const overlayKind = overlayKindFromLocation();
  if (overlayKind !== null) {
    return <OverflowOverlayApp initialKind={overlayKind} />;
  }

  const [isAboutOpen, setIsAboutOpen] = useState(false);
  const [isSettingsOpen, setIsSettingsOpen] = useState(false);
  const [activationMessage, setActivationMessage] = useState<string | null>(null);
  const [notificationPreferences, setNotificationPreferences] =
    useState<NotificationPreferences | null>(null);
  const [setupStatus, setSetupStatus] = useState<SetupStatus | null>(null);
  const [isSetupPending, setIsSetupPending] = useState(false);
  const [isHookActionPending, setIsHookActionPending] = useState(false);
  const [isHookUninstallConfirming, setIsHookUninstallConfirming] = useState(false);
  const [settingsError, setSettingsError] = useState<string | null>(null);
  const [isNotificationTogglePending, setIsNotificationTogglePending] = useState(false);
  const showOverflowOverlay = useCallback((
    kind: OverlayKind,
    anchor: HTMLElement | null,
    itemCount: number,
  ) => {
    const anchorY = anchor?.getBoundingClientRect().top ?? null;
    void invoke("show_overflow_overlay", { kind, anchorY, itemCount });
  }, []);
  const hideOverflowOverlay = useCallback(() => {
    void invoke("hide_overflow_overlay");
  }, []);
  const activateSession = useCallback(async (sessionId: string) => {
    setActivationMessage(null);
    await invoke("hide_popover");
    const result = await invoke<ActivationResult>("activate_agent_session", { sessionId });
    if (result.outcome === "opened_terminal") {
      setActivationMessage(null);
    } else {
      setActivationMessage(result.message);
    }
  }, []);
  const updateNotificationsEnabled = useCallback(async (enabled: boolean) => {
    setIsNotificationTogglePending(true);
    try {
      const preferences = await invoke<NotificationPreferences>("set_notifications_enabled", {
        enabled,
      });
      setNotificationPreferences(preferences);
    } catch {
      setNotificationPreferences((current) => ({
        enabled: false,
        systemStatus:
          current?.systemStatus ?? {
            authorizationStatus: "unknown",
            alertSetting: "unknown",
            notificationCenterSetting: "unknown",
          },
      }));
    } finally {
      setIsNotificationTogglePending(false);
    }
  }, []);
  const refreshSetupStatus = useCallback(async () => {
    try {
      const status = await loadSetupStatus();
      setSetupStatus(status);
      setNotificationPreferences(status.notifications);
    } catch {
      setSetupStatus(null);
    }
  }, []);
  const installHooksFromSettings = useCallback(async () => {
    setIsHookActionPending(true);
    setIsHookUninstallConfirming(false);
    setSettingsError(null);
    try {
      await invoke("install_codex_hooks");
      await refreshSetupStatus();
    } catch {
      setSettingsError("Unable to install Codex hooks");
    } finally {
      setIsHookActionPending(false);
    }
  }, [refreshSetupStatus]);
  const uninstallHooksFromSettings = useCallback(async () => {
    if (!isHookUninstallConfirming) {
      setIsHookUninstallConfirming(true);
      setSettingsError(null);
      return;
    }
    setIsHookActionPending(true);
    setSettingsError(null);
    try {
      await invoke("uninstall_codex_hooks");
      await refreshSetupStatus();
      setIsHookUninstallConfirming(false);
    } catch {
      setSettingsError("Unable to uninstall Codex hooks");
    } finally {
      setIsHookActionPending(false);
    }
  }, [isHookUninstallConfirming, refreshSetupStatus]);
  const runQuickSetup = useCallback(async () => {
    setIsSetupPending(true);
    try {
      await invoke("install_codex_hooks");
      const notifications = await invoke<NotificationPreferences>("set_notifications_enabled", {
        enabled: true,
      });
      setNotificationPreferences(notifications);
      await refreshSetupStatus();
    } finally {
      setIsSetupPending(false);
    }
  }, [refreshSetupStatus]);
  const [summary, setSummary] = useState<AppSummary>(EMPTY_APP_SUMMARY);
  const refreshTimer = useRef<ReturnType<typeof setInterval> | null>(null);
  const hookRefreshTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const isPopoverVisible = useRef(false);
  const latestSummaryRequestId = useRef(0);
  const refreshSummary = useCallback(() => {
    const requestId = latestSummaryRequestId.current + 1;
    latestSummaryRequestId.current = requestId;
    loadSummary()
      .then((nextSummary) => {
        if (requestId !== latestSummaryRequestId.current) {
          return;
        }
        setSummary(nextSummary);
      })
      .catch(() => {
        if (requestId !== latestSummaryRequestId.current) {
          return;
        }
      });
  }, []);

  useEffect(() => {
    refreshSummary();
    void refreshSetupStatus();
    const clearRefreshTimer = () => {
      if (refreshTimer.current !== null) {
        clearInterval(refreshTimer.current);
        refreshTimer.current = null;
      }
    };
    const clearHookRefreshTimer = () => {
      if (hookRefreshTimer.current !== null) {
        clearTimeout(hookRefreshTimer.current);
        hookRefreshTimer.current = null;
      }
    };

    const handlePopoverShown = () => {
      clearRefreshTimer();
      clearHookRefreshTimer();
      isPopoverVisible.current = true;
      refreshSummary();
      refreshTimer.current = setInterval(refreshSummary, USAGE_REFRESH_INTERVAL_MS);
    };

    const handlePopoverHidden = () => {
      clearRefreshTimer();
      clearHookRefreshTimer();
      isPopoverVisible.current = false;
      hideOverflowOverlay();
      setIsAboutOpen(false);
      setIsSettingsOpen(false);
      setIsHookUninstallConfirming(false);
      setSettingsError(null);
    };

    const handleWindowFocus = () => {
      handlePopoverShown();
    };

    window.addEventListener("focus", handleWindowFocus);

    const unlisten = listen<boolean>("harness-bar://popover-visibility", (event) => {
      if (event.payload) {
        handlePopoverShown();
      } else {
        handlePopoverHidden();
      }
    });
    const unlistenSummaryUpdated = listen("harness-bar://summary-updated", () => {
      if (isPopoverVisible.current) {
        clearHookRefreshTimer();
        hookRefreshTimer.current = setTimeout(refreshSummary, HOOK_REFRESH_DEBOUNCE_MS);
      }
    });

    return () => {
      clearRefreshTimer();
      clearHookRefreshTimer();
      window.removeEventListener("focus", handleWindowFocus);
      void unlisten.then((dispose) => dispose());
      void unlistenSummaryUpdated.then((dispose) => dispose());
    };
  }, [refreshSummary, refreshSetupStatus, hideOverflowOverlay]);

  useEffect(() => {
    const openSettingsShortcut = (event: KeyboardEvent) => {
      if (event.metaKey && event.key === "'") {
        event.preventDefault();
        setIsSettingsOpen(true);
      }
    };
    window.addEventListener("keydown", openSettingsShortcut);
    return () => window.removeEventListener("keydown", openSettingsShortcut);
  }, []);

  useEffect(() => {
    const closeOnEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        hideOverflowOverlay();
      }
    };
    window.addEventListener("keydown", closeOnEscape);
    return () => window.removeEventListener("keydown", closeOnEscape);
  }, [hideOverflowOverlay]);

  useEffect(() => {
    if (isAboutOpen || isSettingsOpen) {
      hideOverflowOverlay();
    }
  }, [isAboutOpen, isSettingsOpen, hideOverflowOverlay]);

  useEffect(() => {
    if (!isSettingsOpen) return;
    let cancelled = false;
    setIsHookUninstallConfirming(false);

    async function loadSettingsState() {
      try {
        await refreshSetupStatus();
        const preferences = await invoke<NotificationPreferences>("get_notification_preferences");
        if (!cancelled) {
          setNotificationPreferences(preferences);
        }
      } catch {
        if (!cancelled) {
          setNotificationPreferences({
            enabled: false,
            systemStatus: {
              authorizationStatus: "unknown",
              alertSetting: "unknown",
              notificationCenterSetting: "unknown",
            },
          });
        }
      }
    }

    void loadSettingsState();
    return () => {
      cancelled = true;
    };
  }, [isSettingsOpen, refreshSetupStatus]);

  const { provider, weeklyUsage, recentActivity, sessionSummaries } = summary;
  const liveSessionSummaries = sessionSummaries
    .filter((session) => session.status === "active" || session.status === "waiting")
    .sort((left, right) => {
      if (left.status !== right.status) {
        return left.status === "waiting" ? -1 : 1;
      }
      return sessionSortValue(right) - sessionSortValue(left);
    });
  const visibleSessionSummaries = liveSessionSummaries.slice(0, 3);
  const overflowSessionCount = liveSessionSummaries.length - visibleSessionSummaries.length;
  const displayUsagePercent =
    provider.usagePercent ?? provider.fiveHourUsagePercent;
  const displayRemainingPercent = remainingPercent(displayUsagePercent);
  const weeklyRemainingPercent =
    provider.weeklyUsagePercent === null
      ? null
      : remainingPercent(provider.weeklyUsagePercent);
  const weeklyTokenLabel = formatTokens(provider.tokenCountThisWeek);
  const heatmapUsage = weeklyUsage.length > 0 ? weeklyUsage : EMPTY_WEEKLY_USAGE;
  const visibleRecentActivity = recentActivity.slice(0, 3);
  const overflowActivityCount = recentActivity.length - visibleRecentActivity.length;
  const needsQuickSetup =
    setupStatus !== null &&
    (!setupStatus.codexHooksInstalled || !setupStatus.notifications.enabled);
  const areHooksInstalled = setupStatus?.codexHooksInstalled === true;

  return (
    <main className="popover">
      <section className="agentSwitcher" aria-label="Agent switcher">
        <div className="agentTab">
          <span className="agentIcon">
            <img alt="" src={codexIconUrl} />
          </span>
          <span className="agentName">{provider.name}</span>
          <span className={`agentDot ${provider.status}`} />
          <span className="agentStatus">{statusLabel(provider.status)}</span>
        </div>
      </section>

      {needsQuickSetup && (
        <section className="quickSetup" aria-label="Codex setup">
          <span className="quickSetupIcon">
            <Bell size={15} />
          </span>
          <span className="quickSetupCopy">
            <strong>Connect Codex</strong>
            <em>Install hooks and enable alerts for this Mac.</em>
          </span>
          <button
            className="quickSetupButton"
            disabled={isSetupPending}
            onClick={() => void runQuickSetup()}
            type="button"
          >
            {isSetupPending ? "Setting up..." : "Set up Codex"}
          </button>
        </section>
      )}

      <section className="panelSection usageSection">
        <div className="quotaBlock">
          <div className="quotaHeader">
            <span>5-hour</span>
            <strong>{displayRemainingPercent}%</strong>
          </div>
          <div
            aria-label="5-hour remaining capacity"
            className={`quotaTrack ${displayRemainingPercent < 10 ? "low" : ""}`}
            style={{ "--percent": displayRemainingPercent } as React.CSSProperties}
          >
            <span />
          </div>
          <p className="quotaReset">
            {formatRelativeReset(provider.fiveHourResetAt, provider.resetLabel)}
            <QuotaTooltip
              label="5-hour reset details"
              message={formatSpecificReset(provider.fiveHourResetAt)}
            />
          </p>
        </div>
        <div className="quotaBlock">
          <div className="quotaHeader">
            <span>Weekly</span>
            <strong>{weeklyRemainingPercent ?? "--"}%</strong>
          </div>
          <div
            aria-label="Weekly remaining capacity"
            className={`quotaTrack ${weeklyRemainingPercent !== null && weeklyRemainingPercent < 10 ? "low" : ""}`}
            style={{ "--percent": weeklyRemainingPercent ?? 0 } as React.CSSProperties}
          >
            <span />
          </div>
          <p className="quotaReset weeklyNote">
            {formatRelativeReset(provider.weeklyResetAt, "Reset unknown")}
            <QuotaTooltip
              label="Weekly reset details"
              message={formatSpecificReset(provider.weeklyResetAt)}
            />
          </p>
        </div>
      </section>

      <section className="panelSection heatmapSection">
        <div className="sectionTitle">
          <h2>Weekly token activity</h2>
        </div>
        <div className="heatmap" aria-label="Weekly token activity heatmap">
          <div className="heatmapAxis x">
            {HEATMAP_HOURS.map((hour) => (
              <span key={hour}>{hour % 6 === 0 ? `${hour.toString().padStart(2, "0")}` : ""}</span>
            ))}
          </div>
          <div className="heatmapGrid">
            {heatmapUsage.map((day) => (
              <div className="heatmapRow" key={day.day}>
                <span className="heatmapDay">{HEATMAP_DAY_LABELS.has(day.day) ? day.day : ""}</span>
                {heatmapHourlyPercents(day).map((percent, hour) => (
                  <span
                    aria-label={`${day.day} ${hour.toString().padStart(2, "0")} token intensity`}
                    className={`heatmapCell level${heatmapLevel(percent)}`}
                    key={`${day.day}-${hour}`}
                  />
                ))}
              </div>
            ))}
          </div>
        </div>
        <p className="heatmapSummary">
          <strong>{weeklyTokenLabel}</strong> this week
          <span>{provider.sessionCountThisWeek} sessions</span>
        </p>
      </section>

      <section
        className="panelSection sessionSection"
      >
        <div className="sectionTitle">
          <h2>Sessions</h2>
        </div>
        <div
          className={`sessionList ${liveSessionSummaries.length > 3 ? "scrollable" : ""}`}
          data-testid="session-list"
        >
          {visibleSessionSummaries.length === 0 && (
            <div className="sessionEmpty">No active sessions</div>
          )}
          {visibleSessionSummaries.map((session) => (
            <SessionRow
              key={session.sessionId}
              session={session}
              onActivate={(sessionId) => void activateSession(sessionId)}
            />
          ))}
        </div>
        {overflowSessionCount > 0 && (
          <button
            aria-label={`View remaining ${overflowSessionCount} sessions`}
            className="sectionFooter sessionOverflowTrigger"
            onClick={(event) => {
              showOverflowOverlay("sessions", event.currentTarget, overflowSessionCount);
            }}
            onKeyDown={(event) => {
              if (event.key === "Escape") {
                event.preventDefault();
                hideOverflowOverlay();
              }
            }}
            type="button"
          >
            <span>Remaining {overflowSessionCount}</span>
            <span>View &gt;</span>
          </button>
        )}
        {activationMessage && (
          <p className="activationNotice" role="status">
            {activationMessage}
          </p>
        )}
      </section>

      <section
        className="panelSection activitySection"
      >
        <div className="sectionTitle">
          <h2>Recent activity</h2>
        </div>
        <div className="activityList" data-testid="activity-list">
          {visibleRecentActivity.map((item) => (
            <ActivityRow item={item} key={item.id} />
          ))}
        </div>
        {overflowActivityCount > 0 && (
          <button
            aria-label={`View remaining ${overflowActivityCount} activities`}
            className="sectionFooter sessionOverflowTrigger activityOverflowTrigger"
            onClick={(event) => {
              showOverflowOverlay("activity", event.currentTarget, overflowActivityCount);
            }}
            onKeyDown={(event) => {
              if (event.key === "Escape") {
                event.preventDefault();
                hideOverflowOverlay();
              }
            }}
            type="button"
          >
            <span>Remaining {overflowActivityCount}</span>
            <span>View &gt;</span>
          </button>
        )}
      </section>

      <section aria-label="Plan and model" className="panelSection planRow">
        <div>
          <span>Plan:</span>
          <strong>{provider.planLabel}</strong>
        </div>
        <div>
          <span>Model:</span>
          <strong>{provider.modelLabel}</strong>
        </div>
      </section>

      <nav className="appMenu" aria-label="Application menu">
        <button onClick={() => setIsAboutOpen(true)} type="button">About Harness Bar</button>
        <button onClick={() => setIsSettingsOpen(true)} type="button">
          <Settings size={13} />
          <span>Settings…</span>
          <kbd aria-hidden="true">⌘'</kbd>
        </button>
        <button
          aria-label="Quit Harness Bar ⌘Q"
          onClick={() => void invoke("quit_harness_bar")}
          type="button"
        >
          <Power size={13} />
          <span>Quit Harness Bar</span>
          <kbd>⌘Q</kbd>
        </button>
      </nav>

      {isAboutOpen && (
        <div
          aria-label="About modal backdrop"
          className="modalOverlay"
          onClick={() => setIsAboutOpen(false)}
        >
          <section
            aria-label="About Harness Bar"
            className="compactDialog"
            onClick={(event) => event.stopPropagation()}
            role="dialog"
          >
            <div className="modalHeader aboutHeader">
              <h2>About Harness Bar</h2>
              <button
                aria-label="Close about dialog"
                className="iconButton small"
                onClick={() => setIsAboutOpen(false)}
              >
                <X size={16} />
              </button>
            </div>
            <div className="aboutApp">
              <img alt="" src={harnessLogoUrl} />
              <div>
                <p>Monitor Codex usage, sessions, and intervention alerts from the macOS menu bar.</p>
              </div>
            </div>
          </section>
        </div>
      )}

      {isSettingsOpen && (
        <div
          aria-label="Settings modal backdrop"
          className="modalOverlay"
          onClick={() => setIsSettingsOpen(false)}
        >
          <section
            aria-label="Settings"
            className="compactDialog"
            onClick={(event) => event.stopPropagation()}
            role="dialog"
          >
            <div className="modalHeader">
              <h2>Settings</h2>
              <button
                aria-label="Close settings dialog"
                className="iconButton small"
                onClick={() => setIsSettingsOpen(false)}
              >
                <X size={16} />
              </button>
            </div>
            <div className="settingsRows">
              <div className="settingsRow">
                <span className="settingsCopy">
                  <strong className="settingsTitle">
                    Codex hooks
                    <span
                      aria-label={
                        areHooksInstalled
                          ? "Codex hooks installed"
                          : "Codex hooks not installed"
                      }
                      className={`settingsStatusDot ${areHooksInstalled ? "installed" : ""}`}
                      role="img"
                    />
                  </strong>
                  <em>Capture Codex activity for usage and alerts.</em>
                </span>
                <span className="settingsControls">
                  <button
                    aria-label={
                      areHooksInstalled
                        ? isHookUninstallConfirming
                          ? "Confirm uninstall Codex hooks"
                          : "Uninstall Codex hooks"
                        : "Install Codex hooks"
                    }
                    className={`settingsActionButton ${
                      !areHooksInstalled ? "primary" : isHookUninstallConfirming ? "danger" : ""
                    }`}
                    disabled={isHookActionPending || setupStatus === null}
                    onClick={() =>
                      void (areHooksInstalled
                        ? uninstallHooksFromSettings()
                        : installHooksFromSettings())
                    }
                    type="button"
                  >
                    {isHookActionPending
                      ? areHooksInstalled
                        ? "Uninstalling..."
                        : "Installing..."
                      : areHooksInstalled
                        ? isHookUninstallConfirming
                          ? "Confirm"
                          : "Uninstall"
                        : "Install"}
                  </button>
                </span>
              </div>
              <div className="settingsRow">
                <span className="settingsCopy">
                  <strong>Notifications</strong>
                  <em>Show intervention and completion alerts.</em>
                </span>
                <span className="settingsControls">
                  <button
                    aria-checked={notificationPreferences?.enabled ?? false}
                    aria-label="Notifications"
                    className="switchControl"
                    disabled={isNotificationTogglePending}
                    onClick={() =>
                      void updateNotificationsEnabled(!(notificationPreferences?.enabled ?? false))
                    }
                    role="switch"
                    type="button"
                  >
                    <span />
                  </button>
                </span>
              </div>
              {settingsError && (
                <p className="settingsError" role="status">
                  {settingsError}
                </p>
              )}
            </div>
          </section>
        </div>
      )}
    </main>
  );
}
