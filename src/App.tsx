import { AlertCircle, Bot, CheckCircle2, ChevronDown, Code2, FileText, Info, Plus } from "lucide-react";
import { codexSummary, recentActivity, weeklyUsage } from "./mocks";

function formatHours(seconds: number): string {
  return `${(seconds / 3600).toFixed(1)}h`;
}

function formatMinutes(seconds: number): string {
  return `${Math.round(seconds / 60)}m`;
}

export function App() {
  return (
    <main className="popover">
      <header className="header">
        <h1>Harness Bar</h1>
        <span className="statusBadge">Codex active</span>
      </header>

      <section className="providerRow">
        <button className="providerButton">
          <Bot size={20} />
          <span>{codexSummary.name}</span>
          <ChevronDown size={16} className="chevron" />
        </button>
        <button className="iconButton" aria-label="Add provider">
          <Plus size={20} />
        </button>
      </section>

      <section className="usageCard">
        <div>
          <h2>Agentic usage</h2>
          <p className="usageValue">{codexSummary.usagePercent}% <span>used</span></p>
          <p className="muted">{codexSummary.resetLabel}</p>
          <p className="note"><Info size={14} /> Codex counts toward ChatGPT agentic usage</p>
        </div>
        <div className="ring" style={{ "--percent": codexSummary.usagePercent ?? 0 } as React.CSSProperties}>
          <span>{codexSummary.usagePercent}%</span>
        </div>
      </section>

      <section className="chartCard">
        <h2>This week</h2>
        <div className="chart">
          {weeklyUsage.map((day) => (
            <div className="barSlot" key={day.day}>
              <div className={`bar ${day.source}`} style={{ height: `${day.percent}%` }} />
              <span>{day.day}</span>
            </div>
          ))}
        </div>
      </section>

      <section className="metrics">
        <div><strong>{codexSummary.tasksThisWeek}</strong><span>tasks</span></div>
        <div><strong>{formatHours(codexSummary.activeSecondsThisWeek)}</strong><span>active</span></div>
        <div><strong>{codexSummary.interventionsThisWeek}</strong><span>interventions</span></div>
        <div><strong>{formatMinutes(codexSummary.averageTaskSeconds)}</strong><span>avg task</span></div>
      </section>

      <section className="activityCard">
        <div className="sectionTitle"><h2>Recent activity</h2><button>View all</button></div>
        {recentActivity.map((item) => (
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
        <div><span>Plan:</span><strong>{codexSummary.planLabel}</strong></div>
        <div><span>Model:</span><strong>{codexSummary.modelLabel}</strong></div>
        <div><span>Credits:</span><strong className="success">{codexSummary.creditsLabel}</strong></div>
      </section>
    </main>
  );
}
