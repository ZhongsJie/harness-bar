import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  AlertCircle,
  Bot,
  CheckCircle2,
  ChevronDown,
  Code2,
  FileText,
  Info,
  Plus,
  Terminal,
  X,
} from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import type { ActivityItem, DailyUsage, ProviderSummary, SessionSummary } from "./types";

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

const providerOptions = [
  {
    name: "Codex",
    description: "AI coding agent by OpenAI",
    status: "Configured",
    configured: true,
  },
  {
    name: "Claude",
    description: "Anthropic AI assistant",
    status: "Coming soon",
    configured: false,
  },
  {
    name: "Gemini",
    description: "Google AI assistant",
    status: "Coming soon",
    configured: false,
  },
  {
    name: "OpenRouter",
    description: "Access multiple models via OpenRouter",
    status: "Coming soon",
    configured: false,
  },
];

const USAGE_REFRESH_INTERVAL_MS = 60_000;
const HOOK_REFRESH_DEBOUNCE_MS = 250;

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

function formatResetLabel(resetAt: string | null, fallback: string): string {
  if (!resetAt) return fallback;
  return `Resets ${new Date(resetAt).toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "numeric",
    minute: "2-digit",
  })}`;
}

function formatResetValue(resetAt: string | null): string {
  if (!resetAt) return "unknown";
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

function sessionStatusLabel(status: string): string {
  if (status === "waiting") return "needs input";
  if (status === "ended") return "ended";
  return "active";
}

function sessionWorkspaceLabel(workspace: string | null): string {
  if (!workspace) return "unknown";
  const parts = workspace.split("/");
  return parts[parts.length - 1] || workspace;
}

function shortSessionLabel(sessionId: string): string {
  return sessionId.slice(0, 8);
}

export function App() {
  const [isProviderModalOpen, setIsProviderModalOpen] = useState(false);
  const [activationMessage, setActivationMessage] = useState<string | null>(null);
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
  const [isActivityExpanded, setIsActivityExpanded] = useState(false);
  const [summary, setSummary] = useState<AppSummary | null>(null);
  const [initialLoadFailed, setInitialLoadFailed] = useState(false);
  const refreshTimer = useRef<ReturnType<typeof setInterval> | null>(null);
  const hookRefreshTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const isPopoverVisible = useRef(false);
  const hasLoadedSummary = useRef(false);
  const refreshSummary = useCallback(() => {
    invoke<AppSummary>("get_app_summary")
      .then((nextSummary) => {
        hasLoadedSummary.current = true;
        setSummary(nextSummary);
        setInitialLoadFailed(false);
      })
      .catch(() => {
        if (!hasLoadedSummary.current) {
          setInitialLoadFailed(true);
        }
      });
  }, []);

  useEffect(() => {
    refreshSummary();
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
    const unlisten = listen<boolean>("harness-bar://popover-visibility", (event) => {
      clearRefreshTimer();
      clearHookRefreshTimer();
      isPopoverVisible.current = event.payload;
      if (event.payload) {
        refreshSummary();
        refreshTimer.current = setInterval(refreshSummary, USAGE_REFRESH_INTERVAL_MS);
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
      void unlisten.then((dispose) => dispose());
      void unlistenSummaryUpdated.then((dispose) => dispose());
    };
  }, [refreshSummary]);

  if (summary === null) {
    return (
      <main className="popover loadingPopover">
        <p className="loadingMessage">
          {initialLoadFailed ? "Unable to load usage" : "Loading usage..."}
        </p>
      </main>
    );
  }

  const { provider, weeklyUsage, recentActivity, sessionSummaries } = summary;
  const liveSessionSummaries = sessionSummaries.filter(
    (session) => session.status === "active" || session.status === "waiting",
  );
  const displayUsagePercent =
    provider.usagePercent ?? provider.fiveHourUsagePercent;
  const displayRemainingPercent = remainingPercent(displayUsagePercent);
  const weeklyRemainingPercent =
    provider.weeklyUsagePercent === null
      ? null
      : remainingPercent(provider.weeklyUsagePercent);

  return (
    <main className="popover">
      <header className="header">
        <h1>Harness Bar</h1>
        <span className={`statusBadge ${provider.status}`}>
          {statusLabel(provider.status)}
        </span>
      </header>

      <section className="providerRow">
        <button className="providerButton">
          <Bot size={20} />
          <span>{provider.name}</span>
          <ChevronDown size={16} className="chevron" />
        </button>
        <button
          className="iconButton"
          aria-label="Add provider"
          onClick={() => setIsProviderModalOpen(true)}
        >
          <Plus size={20} />
        </button>
      </section>

      <section className="usageCard">
        <div>
          <h2>Agentic remaining</h2>
          <p className="usageValue">
            {displayRemainingPercent}% <span>remaining</span>
          </p>
          <p className="note">
            <Info size={14} /> {formatResetLabel(provider.fiveHourResetAt, provider.resetLabel)}
          </p>
          {weeklyRemainingPercent !== null && (
            <p className="note weeklyNote">
              Weekly remaining <strong>{weeklyRemainingPercent}%</strong>
              {provider.weeklyResetAt && (
                <> &middot; {formatResetLabel(provider.weeklyResetAt, "")}</>
              )}
            </p>
          )}
        </div>
        <div
          aria-label="Agentic usage ring"
          className="ring"
          style={{ "--percent": displayRemainingPercent } as React.CSSProperties}
        >
          <span>{displayRemainingPercent}%</span>
        </div>
      </section>

      <section className="chartCard">
        <h2>This week</h2>
        <div className="chart">
          {weeklyUsage.map((day) => (
            <div className="barSlot" key={day.day}>
              <div
                className={`bar ${day.source}`}
                style={{ height: `${remainingPercent(day.percent)}%` }}
              />
              <span>{day.day}</span>
            </div>
          ))}
        </div>
      </section>

      <section className="metrics">
        <div>
          <strong>{provider.sessionCountThisWeek}</strong>
          <span>sessions</span>
        </div>
        <div>
          <strong>{formatResetValue(provider.fiveHourResetAt)}</strong>
          <span>reset</span>
        </div>
        <div>
          <strong>{formatDuration(provider.currentSessionSeconds)}</strong>
          <span>current</span>
        </div>
        <div>
          <strong>{formatTokens(provider.tokenCountThisWeek)}</strong>
          <span>tokens</span>
        </div>
      </section>

      {liveSessionSummaries.length > 0 && (
        <section className="sessionCard">
          <h2>Sessions</h2>
          <div
            className={`sessionList ${liveSessionSummaries.length > 2 ? "scrollable" : ""}`}
            data-testid="session-list"
          >
            {liveSessionSummaries.map((session) => (
              <div
                aria-label={`Open ${sessionWorkspaceLabel(session.workspace)} Codex session`}
                className="sessionItem"
                key={session.sessionId}
                onClick={() => void activateSession(session.sessionId)}
                onKeyDown={(event) => {
                  if (event.key === "Enter" || event.key === " ") {
                    event.preventDefault();
                    void activateSession(session.sessionId);
                  }
                }}
                role="button"
                tabIndex={0}
                title="Open Codex session"
              >
                <span className={`sessionDot ${session.status}`} />
                <span className="sessionWorkspace">
                  <Terminal size={12} />
                  {sessionWorkspaceLabel(session.workspace)}
                </span>
                <span className="activitySession">
                  {shortSessionLabel(session.sessionId)}
                </span>
                <span className="sessionMeta">
                  {formatTokens(session.tokenCount)} &middot; {formatDuration(session.activeSeconds)}
                </span>
                <span className={`sessionStatus ${session.status}`}>
                  {sessionStatusLabel(session.status)}
                </span>
              </div>
            ))}
          </div>
          {activationMessage && (
            <p className="activationNotice" role="status">
              {activationMessage}
            </p>
          )}
        </section>
      )}

      <section className="activityCard">
        <div className="sectionTitle">
          <h2>Recent activity</h2>
          <button onClick={() => setIsActivityExpanded((expanded) => !expanded)}>
            {isActivityExpanded ? "Collapse" : "View all"}
          </button>
        </div>
        <div
          className={`activityList ${isActivityExpanded ? "expanded" : ""}`}
          data-testid="activity-list"
        >
          {(isActivityExpanded ? recentActivity : recentActivity.slice(0, 3)).map((item) => (
            <div className="activityItem" key={item.id}>
              <span className={`activityIcon ${item.kind}`}>
                {item.kind === "code" && <Code2 size={15} />}
                {item.kind === "success" && <CheckCircle2 size={15} />}
                {item.kind === "warning" && <AlertCircle size={15} />}
                {item.kind === "review" && <FileText size={15} />}
              </span>
              <span>{item.title}</span>
              <span className="activitySession">{item.sessionLabel ?? "global"}</span>
              <em>{item.occurredLabel}</em>
            </div>
          ))}
        </div>
      </section>

      <section className="footerCard">
        <div>
          <span>Plan:</span>
          <strong>{provider.planLabel}</strong>
        </div>
        <div>
          <span>Model:</span>
          <strong>{provider.modelLabel}</strong>
        </div>
        <div>
          <span>Credits:</span>
          <strong className="success">{provider.creditsLabel}</strong>
        </div>
      </section>

      {isProviderModalOpen && (
        <div className="modalOverlay">
          <section
            aria-label="Add provider"
            className="providerModal"
            role="dialog"
          >
            <div className="modalHeader">
              <h2>Add provider</h2>
              <button
                aria-label="Close provider modal"
                className="iconButton small"
                onClick={() => setIsProviderModalOpen(false)}
              >
                <X size={16} />
              </button>
            </div>
            <div className="providerList">
              {providerOptions.map((option) => (
                <button
                  className="providerOption"
                  disabled={!option.configured}
                  key={option.name}
                >
                  <span className="providerMark">
                    <Bot size={17} />
                  </span>
                  <span className="providerCopy">
                    <strong>{option.name}</strong>
                    <em>{option.description}</em>
                  </span>
                  <span
                    className={`providerState ${
                      option.configured ? "configured" : ""
                    }`}
                  >
                    {option.status}
                  </span>
                </button>
              ))}
            </div>
          </section>
        </div>
      )}
    </main>
  );
}
