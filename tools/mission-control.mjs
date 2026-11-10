#!/usr/bin/env node
import http from "node:http";
import { readFileSync, existsSync, watch } from "node:fs";
import { execSync } from "node:child_process";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(__dirname, "..");
const opsDir = resolve(repoRoot, ".polemos-ops");
const statePath = resolve(opsDir, "state.json");
const eventsPath = resolve(opsDir, "events.jsonl");

const HOST = process.env.POLEMOS_OPS_HOST || "127.0.0.1";
const PORT = Number(process.env.POLEMOS_OPS_PORT || 4400);

function readSnapshot() {
  let state = {};
  if (existsSync(statePath)) {
    try {
      state = JSON.parse(readFileSync(statePath, "utf8"));
    } catch {
      state = { error: "Failed to parse state.json" };
    }
  }

  let events = [];
  if (existsSync(eventsPath)) {
    try {
      const lines = readFileSync(eventsPath, "utf8")
        .split(/\r?\n/)
        .filter(Boolean);
      events = lines.slice(-50).map((line) => {
        try {
          return JSON.parse(line);
        } catch {
          return { raw: line };
        }
      });
    } catch {
      events = [];
    }
  }

  let dirtyFiles = [];
  let recentCommits = [];
  try {
    const porcelain = execSync("git status --porcelain", {
      cwd: repoRoot,
      stdio: ["ignore", "pipe", "ignore"],
    })
      .toString("utf8")
      .trim();
    dirtyFiles = porcelain ? porcelain.split(/\r?\n/).filter(Boolean) : [];
  } catch {
    dirtyFiles = [];
  }

  try {
    const logOut = execSync("git log -n 8 --oneline", {
      cwd: repoRoot,
      stdio: ["ignore", "pipe", "ignore"],
    })
      .toString("utf8")
      .trim();
    recentCommits = logOut ? logOut.split(/\r?\n/).filter(Boolean) : [];
  } catch {
    recentCommits = [];
  }

  return {
    timestamp: new Date().toISOString(),
    state,
    git_hygiene: {
      dirty_file_count: dirtyFiles.length,
      dirty_files: dirtyFiles,
      recent_commits: recentCommits,
    },
    events,
  };
}

const INDEX_HTML = `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <title>PROJECT POLEMOS // Mission Control Telemetry</title>
  <style>
    :root {
      --bg: #0b1017;
      --panel: #131c27;
      --border: #25364a;
      --text: #dce6f2;
      --muted: #8aa0b8;
      --ok: #2ecc71;
      --warn: #f1c40f;
      --err: #e74c3c;
      --accent: #3498db;
    }
    * { box-sizing: border-box; }
    body {
      margin: 0;
      padding: 20px;
      font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
      background: var(--bg);
      color: var(--text);
    }
    header {
      display: flex;
      justify-content: space-between;
      align-items: center;
      border-bottom: 1px solid var(--border);
      padding-bottom: 12px;
      margin-bottom: 18px;
    }
    .grid {
      display: grid;
      grid-template-columns: repeat(2, 1fr);
      gap: 16px;
    }
    .panel {
      background: var(--panel);
      border: 1px solid var(--border);
      border-radius: 6px;
      padding: 14px;
    }
    h2 {
      margin: 0 0 10px 0;
      font-size: 14px;
      text-transform: uppercase;
      color: var(--accent);
      letter-spacing: 0.06em;
    }
    table {
      width: 100%;
      border-collapse: collapse;
      font-size: 12px;
    }
    th, td {
      text-align: left;
      padding: 6px 8px;
      border-bottom: 1px solid var(--border);
    }
    .badge {
      padding: 2px 6px;
      border-radius: 4px;
      font-size: 11px;
      font-weight: bold;
    }
    .DONE, .PASS { background: rgba(46, 204, 113, 0.2); color: var(--ok); }
    .IN_PROGRESS { background: rgba(241, 196, 15, 0.2); color: var(--warn); }
    .PENDING, .PLANNED { background: rgba(138, 160, 184, 0.15); color: var(--muted); }
    .FAIL { background: rgba(231, 76, 60, 0.2); color: var(--err); }
    pre {
      margin: 0;
      font-size: 11px;
      max-height: 220px;
      overflow-y: auto;
      color: var(--muted);
    }
  </style>
</head>
<body>
  <header>
    <div>
      <strong>PROJECT POLEMOS // LIVE MISSION CONTROL</strong>
      <div id="subtitle" style="font-size:12px;color:var(--muted);">Connecting SSE...</div>
    </div>
    <div id="hygiene-pill" class="badge">TREE: CHECKING</div>
  </header>
  <div class="grid">
    <section class="panel">
      <h2>1. Active Phase & Task Matrix</h2>
      <table id="tasks-table">
        <thead><tr><th>Task</th><th>Title</th><th>Status</th><th>Commit</th></tr></thead>
        <tbody></tbody>
      </table>
    </section>
    <section class="panel">
      <h2>2. 4-Ring Architecture DAG Gate</h2>
      <table id="rings-table">
        <thead><tr><th>Ring</th><th>Packages / Crates</th><th>Gate</th></tr></thead>
        <tbody></tbody>
      </table>
    </section>
    <section class="panel">
      <h2>3. Working Tree Hygiene & Commits</h2>
      <div id="git-summary" style="font-size:12px;margin-bottom:8px;"></div>
      <pre id="git-log"></pre>
    </section>
    <section class="panel">
      <h2>4. Persona 1-5 Sign-Off & Flight Recorder</h2>
      <table id="personas-table" style="margin-bottom:10px;">
        <thead><tr><th>Persona</th><th>Name</th><th>Status</th></tr></thead>
        <tbody></tbody>
      </table>
      <pre id="events-log"></pre>
    </section>
  </div>
  <script>
    function render(snap) {
      document.getElementById("subtitle").textContent =
        "Updated: " + snap.timestamp + " | Active Task: " + (snap.state.active_task || "NONE");
      const dirty = snap.git_hygiene.dirty_file_count;
      const pill = document.getElementById("hygiene-pill");
      pill.textContent = dirty === 0 ? "TREE: CLEAN (0 DIRTY)" : "TREE: DIRTY (" + dirty + " FILES)";
      pill.className = "badge " + (dirty === 0 ? "PASS" : "IN_PROGRESS");

      const tasksBody = document.querySelector("#tasks-table tbody");
      tasksBody.innerHTML = (snap.state.tasks || []).map(t =>
        "<tr><td>" + t.id + "</td><td>" + t.title + "</td><td><span class='badge " + t.status + "'>" +
        t.status + "</span></td><td>" + (t.commit_sha || "-") + "</td></tr>"
      ).join("");

      const ringsBody = document.querySelector("#rings-table tbody");
      const rings = snap.state.rings || {};
      ringsBody.innerHTML = Object.keys(rings).map(k => {
        const r = rings[k];
        return "<tr><td>" + r.name + "</td><td>" + (r.members || []).join(", ") +
          "</td><td><span class='badge " + r.status + "'>" + r.status + "</span></td></tr>";
      }).join("");

      document.getElementById("git-summary").textContent =
        "Dirty Files: " + dirty + " | Recent Commits: " + (snap.git_hygiene.recent_commits || []).length;
      document.getElementById("git-log").textContent =
        (snap.git_hygiene.recent_commits || []).join("\\n") || "No commits yet.";

      const personasBody = document.querySelector("#personas-table tbody");
      personasBody.innerHTML = (snap.state.personas || []).map(p =>
        "<tr><td>" + p.id + "</td><td>" + p.name + "</td><td><span class='badge " + p.status + "'>" +
        p.status + "</span></td></tr>"
      ).join("");

      document.getElementById("events-log").textContent =
        (snap.events || []).slice(-10).map(e =>
          "[" + e.ts + "] " + e.task_id + " $ " + e.cmd + " -> exit=" + e.exit_code +
          " (" + e.duration_ms + "ms, dirty=" + e.dirty_file_count + ")"
        ).join("\\n");
    }

    fetch("/api/snapshot").then(r => r.json()).then(render);
    const es = new EventSource("/events");
    es.onmessage = (ev) => render(JSON.parse(ev.data));
  </script>
</body>
</html>`;

const sseClients = new Set();

function broadcast() {
  const payload = `data: ${JSON.stringify(readSnapshot())}\n\n`;
  for (const res of sseClients) {
    res.write(payload);
  }
}

if (existsSync(opsDir)) {
  try {
    watch(opsDir, () => broadcast());
  } catch {
    // Polling fallback still pushes every 3 seconds
  }
}
setInterval(broadcast, 3000).unref();

const server = http.createServer((req, res) => {
  const url = req.url || "/";
  if (url.startsWith("/api/snapshot")) {
    const snap = readSnapshot();
    res.writeHead(200, {
      "Content-Type": "application/json; charset=utf-8",
      "Cache-Control": "no-store",
    });
    res.end(JSON.stringify(snap, null, 2));
    return;
  }
  if (url.startsWith("/events")) {
    res.writeHead(200, {
      "Content-Type": "text/event-stream",
      "Cache-Control": "no-cache",
      Connection: "keep-alive",
    });
    res.write(`data: ${JSON.stringify(readSnapshot())}\n\n`);
    sseClients.add(res);
    req.on("close", () => sseClients.delete(res));
    return;
  }
  res.writeHead(200, { "Content-Type": "text/html; charset=utf-8" });
  res.end(INDEX_HTML);
});

server.listen(PORT, HOST, () => {
  console.log(`Polemos Mission Control listening on http://${HOST}:${PORT}`);
});
