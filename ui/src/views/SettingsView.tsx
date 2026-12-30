import { useState } from "react";
import { PageHeader } from "../components/PageHeader";
import type { OnlineController } from "../lib/online";
import { AppearancePanel } from "../modules/appearance";
import { DiscordPanel } from "./DiscordPanel";
import { OnlinePanel } from "./OnlinePanel";
import { SecurityPanel } from "./SecurityPanel";

type Pane = "appearance" | "discord" | "online" | "security";

const PANES: Array<{ id: Pane; label: string }> = [
  { id: "appearance", label: "Appearance" },
  { id: "discord", label: "Discord" },
  { id: "online", label: "Online" },
  { id: "security", label: "Security & Trust" },
];

/** `online` is the app's one controller for looking games up. */
export default function SettingsView({ online }: { online?: OnlineController }) {
  const [pane, setPane] = useState<Pane>("appearance");
  return (
    <>
      <PageHeader title="Settings" subtitle="Appearance, Discord presence, looking games up online, and Security & Trust live here." />
      <div className="seg" role="tablist" aria-label="Settings sections">
        {PANES.map((p) => (
          <button key={p.id} type="button" role="tab" aria-selected={pane === p.id} className={pane === p.id ? "selected" : ""} onClick={() => setPane(p.id)}>
            {p.label}
          </button>
        ))}
      </div>
      <div className="pane" role="tabpanel">
        {pane === "appearance" && <AppearancePanel />}
        {pane === "discord" && <DiscordPanel />}
        {pane === "online" && <OnlinePanel online={online} />}
        {pane === "security" && <SecurityPanel />}
      </div>
    </>
  );
}
