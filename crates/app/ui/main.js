// Polls the server status through the `server_status` command and shows it.
const POLL_MS = 5000;
const { invoke } = window.__TAURI__.core;

async function refresh() {
  const label = document.getElementById("server-status");
  const detail = document.getElementById("server-detail");
  const status = await invoke("server_status");
  label.dataset.state = status.reachable ? "reachable" : "unreachable";
  label.textContent = status.reachable ? "reachable" : "unreachable";
  detail.textContent = status.reachable
    ? `${status.server_url} · server time ${new Date(status.server_time_ms).toLocaleTimeString()}`
    : `${status.server_url} · ${status.error}`;
}

refresh();
setInterval(refresh, POLL_MS);
