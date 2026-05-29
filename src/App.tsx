import { invoke } from "@tauri-apps/api/core";
import {
  AlertCircle,
  Bot,
  CheckCircle2,
  ChevronDown,
  Code2,
  FileText,
  Info,
  Plus,
  X,
} from "lucide-react";
import { useEffect, useState } from "react";
import {
  codexSummary,
  recentActivity as fallbackActivity,
  weeklyUsage as fallbackWeeklyUsage,
} from "./mocks";
import type { ActivityItem, DailyUsage, ProviderSummary } from "./types";

interface AppSummary {
  provider: ProviderSummary;
  weeklyUsage: DailyUsage[];
  recentActivity: ActivityItem[];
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
    description: "Anthropic's AI assistant",
    status: "Coming soon",
    configured: false,
  },
  {
    name: "Gemini",
    description: "Google's AI assistant",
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

function formatHours(seconds: number): string {
  return `${(seconds / 3600).toFixed(1)}h`;
}

function formatMinutes(seconds: number): string {
  return `${Math.round(seconds / 60)}m`;
}

function statusLabel(status: ProviderSummary["status"]): string {
  if (status === "waiting") return "Waiting for input";
  if (status === "degraded") return "Codex degraded";
  if (status === "disconnected") return "Disconnected";
  return "Codex active";
}

export function App() {
  const [isProviderModalOpen, setIsProviderModalOpen] = useState(false);
  const [summary, setSummary] = useState<AppSummary>({
    provider: codexSummary,
    weeklyUsage: fallbackWeeklyUsage,
    recentActivity: fallbackActivity,
  });

  useEffect(() => {
    invoke<AppSummary>("get_app_summary")
      .then(setSummary)
      .catch(() => {
        setSummary({
          provider: codexSummary,
          weeklyUsage: fallbackWeeklyUsage,
          recentActivity: fallbackActivity,
        });
      });
  }, []);

  const { provider, weeklyUsage, recentActivity } = summary;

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
          <h2>Agentic usage</h2>
          <p className="usageValue">
            {provider.usagePercent ?? 0}% <span>used</span>
          </p>
          <p className="muted">{provider.resetLabel}</p>
          <p className="note">
            <Info size={14} /> Codex counts toward ChatGPT agentic usage
          </p>
        </div>
        <div
          className="ring"
          style={{ "--percent": provider.usagePercent ?? 0 } as React.CSSProperties}
        >
          <span>{provider.usagePercent ?? 0}%</span>
        </div>
      </section>

      <section className="chartCard">
        <h2>This week</h2>
        <div className="chart">
          {weeklyUsage.map((day) => (
            <div className="barSlot" key={day.day}>
              <div
                className={`bar ${day.source}`}
                style={{ height: `${day.percent}%` }}
              />
              <span>{day.day}</span>
            </div>
          ))}
        </div>
      </section>

      <section className="metrics">
        <div>
          <strong>{provider.tasksThisWeek}</strong>
          <span>tasks</span>
        </div>
        <div>
          <strong>{formatHours(provider.activeSecondsThisWeek)}</strong>
          <span>active</span>
        </div>
        <div>
          <strong>{provider.interventionsThisWeek}</strong>
          <span>interventions</span>
        </div>
        <div>
          <strong>{formatMinutes(provider.averageTaskSeconds)}</strong>
          <span>avg task</span>
        </div>
      </section>

      <section className="activityCard">
        <div className="sectionTitle">
          <h2>Recent activity</h2>
          <button>View all</button>
        </div>
        {recentActivity.slice(0, 3).map((item) => (
          <div className="activityItem" key={item.id}>
            <span className={`activityIcon ${item.kind}`}>
              {item.kind === "code" && <Code2 size={15} />}
              {item.kind === "success" && <CheckCircle2 size={15} />}
              {item.kind === "warning" && <AlertCircle size={15} />}
              {item.kind === "review" && <FileText size={15} />}
            </span>
            <span>{item.title}</span>
            <em>{item.occurredLabel}</em>
          </div>
        ))}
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
