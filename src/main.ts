import "./styles.css";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { ask, message } from "@tauri-apps/plugin-dialog";
import {
  isPermissionGranted,
  requestPermission,
  sendNotification,
} from "@tauri-apps/plugin-notification";

interface Model {
  name: string;
  source: string;
  agentic: boolean;
  loaded: boolean;
}

interface Snapshot {
  models: Model[];
  current: string | null;
  host: string;
  port: number;
}

interface Status {
  name: string;
  pid: number;
  ready: boolean;
  ids: string[];
  uptime: number;
  url: string;
}

interface SwitchEvent {
  event: "starting" | "progress" | "ready";
  name?: string;
  elapsed?: number;
  seconds?: number;
  ids?: string[];
}

const modelsEl = document.querySelector<HTMLDivElement>("#models")!;
const statusEl = document.querySelector<HTMLDivElement>("#status")!;
const endpointEl = document.querySelector<HTMLSpanElement>("#endpoint")!;
const versionEl = document.querySelector<HTMLSpanElement>("#version")!;
const startBtn = document.querySelector<HTMLButtonElement>("#start")!;
const stopBtn = document.querySelector<HTMLButtonElement>("#stop")!;
const hideBtn = document.querySelector<HTMLButtonElement>("#hide")!;

let snapshot: Snapshot | null = null;
let selected: string | null = null;
let busy = false;

function shortName(name: string): string {
  return name.length > 18 ? `${name.slice(0, 17)}…` : name;
}

function updateStartLabel(): void {
  if (busy) return;
  if (!selected) {
    startBtn.textContent = "Select model";
  } else if (!snapshot?.current) {
    startBtn.textContent = "Start";
  } else if (selected === snapshot.current) {
    startBtn.textContent = "Reload";
  } else {
    startBtn.textContent = `Switch to ${shortName(selected)}`;
  }
}

async function notify(title: string, body: string): Promise<void> {
  let granted = await isPermissionGranted();
  if (!granted) {
    granted = (await requestPermission()) === "granted";
  }
  if (granted) {
    sendNotification({ title, body });
  }
}

function setStatus(text: string, progressSeconds?: number): void {
  statusEl.replaceChildren(document.createTextNode(text));
  statusEl.classList.toggle("busy", progressSeconds !== undefined);
  if (progressSeconds !== undefined) {
    const bar = document.createElement("span");
    bar.className = "progress";
    bar.setAttribute("aria-hidden", "true");
    const lit = Math.min(8, Math.max(1, Math.floor(progressSeconds / 2) + 1));
    for (let i = 0; i < 8; i++) {
      const cell = document.createElement("i");
      if (i < lit) cell.className = "on";
      bar.append(cell);
    }
    statusEl.append(bar);
  }
}

function render(snap: Snapshot): void {
  snapshot = snap;
  if (!snap.models.some((m) => m.name === selected)) selected = null;
  endpointEl.textContent = `http://${snap.host}:${snap.port}`;
  modelsEl.replaceChildren();

  snap.models.forEach((m, i) => {
    const row = document.createElement("button");
    row.type = "button";
    row.className = "dir-row";
    row.setAttribute("role", "option");
    row.setAttribute("aria-selected", String(m.name === selected));
    row.dataset.name = m.name;

    const idx = document.createElement("span");
    idx.className = "idx";
    idx.textContent = String(i + 1).padStart(2, "0");

    const nm = document.createElement("span");
    nm.className = "nm";
    nm.textContent = m.name;

    const tag = document.createElement("span");
    tag.className = "tag";
    if (m.loaded) tag.textContent = "loaded";
    else if (!m.agentic) tag.textContent = "not for coding";

    row.append(idx, nm, tag);
    modelsEl.append(row);
  });

  startBtn.disabled = busy || selected === null;
  stopBtn.disabled = busy || !snap.current;
  updateStartLabel();
}

async function refresh(): Promise<void> {
  try {
    const snap = await invoke<Snapshot>("list_models");
    render(snap);
    const st = await invoke<Status | null>("status");
    if (st) {
      const ids = st.ids.length ? st.ids.join(", ") : "no id";
      setStatus(`${st.name} · ${st.ready ? "ready" : "loading"} · ${ids}`);
    } else {
      setStatus("No model loaded");
    }
    stopBtn.disabled = busy || !st;
  } catch (e) {
    setStatus(String(e));
  }
}

async function startSelected(): Promise<void> {
  if (busy || !selected || !snapshot) return;
  const name = selected;

  const st = await invoke<Status | null>("status").catch(() => null);
  if (name === snapshot.current && st?.ready) {
    const ok = await ask(
      `${name} is already loaded and serving requests.\n\nReload it anyway?`,
      { title: "llm", kind: "warning" },
    );
    if (!ok) return;
  }

  const swapping = !!snapshot.current && name !== snapshot.current;
  busy = true;
  startBtn.disabled = true;
  stopBtn.disabled = true;
  startBtn.textContent = swapping ? "Switching..." : "Starting...";
  setStatus(`${swapping ? "Switching to" : "Starting"} ${name}...`, 0);
  await notify("llm", `Loading ${name}...`);

  try {
    const result = await invoke<{ seconds: number; ids: string[] }>(
      "switch_model",
      { name },
    );
    setStatus(`Ready in ${result.seconds}s · ${result.ids[0] ?? "?"}`);
    await notify(name, `Ready in ${result.seconds}s - serving ${result.ids[0] ?? "?"}`);
  } catch (e) {
    setStatus(`Failed: ${e}`);
    await message(String(e), { title: "llm", kind: "error" });
  } finally {
    busy = false;
    await refresh();
  }
}

modelsEl.addEventListener("click", (e) => {
  const row = (e.target as HTMLElement).closest<HTMLButtonElement>(".dir-row");
  if (!row?.dataset.name || busy) return;
  selected = row.dataset.name;
  if (snapshot) render(snapshot);
});

startBtn.addEventListener("click", () => void startSelected());

stopBtn.addEventListener("click", async () => {
  if (busy) return;
  const st = await invoke<Status | null>("status").catch(() => null);
  if (!st) {
    setStatus("Nothing running.");
    return;
  }
  busy = true;
  startBtn.disabled = true;
  stopBtn.disabled = true;
  startBtn.textContent = "Stopping...";
  setStatus("Stopping server...");
  try {
    await invoke("stop_server");
    setStatus("Server stopped.");
    await notify("llm", "Server stopped.");
  } catch (e) {
    setStatus(`Failed: ${e}`);
    await message(String(e), { title: "llm", kind: "error" });
  } finally {
    busy = false;
    await refresh();
  }
});

hideBtn.addEventListener("click", async () => {
  try {
    await invoke("hide_window");
  } catch (e) {
    await message(String(e), { title: "llm", kind: "error" });
  }
});

async function init(): Promise<void> {
  await listen<SwitchEvent>("switch-event", (e) => {
    const ev = e.payload;
    if (ev.event === "starting") {
      setStatus(`Loading ${ev.name ?? ""}...`, 0);
    } else if (ev.event === "progress") {
      setStatus(`Loading... ${ev.elapsed}s`, ev.elapsed);
    } else if (ev.event === "ready") {
      setStatus(`Ready in ${ev.seconds}s`, ev.seconds);
    }
  });

  await listen("server-stopped", async () => {
    await notify("llm", "Server stopped.");
    await refresh();
  });

  await listen<string>("app-error", async (e) => {
    await message(e.payload, { title: "llm", kind: "error" });
  });

  versionEl.textContent = `v${await invoke<string>("app_version")}`;
  await refresh();
}

void init();
