const invoke = window.__TAURI__?.core?.invoke;

const els = {
  statePill: document.getElementById("state-pill"),
  kernelBadge: document.getElementById("kernel-badge"),
  armedBadge: document.getElementById("armed-badge"),
  stepList: document.getElementById("step-list"),
  errorText: document.getElementById("error-text"),
  hwndInput: document.getElementById("hwnd-input"),
  exeInput: document.getElementById("exe-input"),
  targetConfirm: document.getElementById("target-confirm"),
  btnAiMap: document.getElementById("btn-ai-map"),
  btnReject: document.getElementById("btn-reject"),
  btnApprove: document.getElementById("btn-approve"),
  btnSave: document.getElementById("btn-save"),
  btnUnlock: document.getElementById("btn-unlock"),
};

function render(snap) {
  els.statePill.textContent = snap.state;

  els.kernelBadge.textContent = snap.kernel_ready ? "KERNEL READY" : "KERNEL DISCONNECTED";
  els.kernelBadge.className = snap.kernel_ready ? "badge badge-ok" : "badge badge-warn";

  els.armedBadge.textContent = snap.is_armed ? "ARMED (TRAY)" : "DISARMED";
  els.armedBadge.className = snap.is_armed ? "badge badge-ok" : "badge badge-muted";

  els.stepList.innerHTML = "";
  for (const line of snap.masked_steps || []) {
    const li = document.createElement("li");
    li.textContent = line;
    els.stepList.appendChild(li);
  }

  els.errorText.textContent = snap.last_error
    ? `Locked (${snap.last_error})`
    : "No active error.";

  els.btnAiMap.disabled = snap.state !== "S1IdleEditing";
  els.btnReject.disabled = snap.state !== "S3DraftReview";
  els.btnApprove.disabled = snap.state !== "S3DraftReview";
  els.btnSave.disabled = snap.state !== "S4ApprovedVisualCheck";
  els.targetConfirm.disabled = snap.state !== "S5SequenceSaved";
  els.btnUnlock.disabled = snap.state !== "S9ErrorLocked";
}

async function refresh() {
  if (!invoke) return;
  render(await invoke("get_snapshot"));
}

els.btnAiMap.addEventListener("click", async () => {
  if (!invoke) return;
  render(await invoke("request_ai_map"));
});

els.btnReject.addEventListener("click", async () => {
  if (!invoke) return;
  render(await invoke("reject_draft"));
});

els.btnApprove.addEventListener("click", async () => {
  if (!invoke) return;
  render(await invoke("approve_sequence"));
});

els.btnSave.addEventListener("click", async () => {
  if (!invoke) return;
  render(await invoke("save_sequence", { allSecretsExistInKeyring: true }));
});

els.targetConfirm.addEventListener("change", async (e) => {
  if (!invoke || !e.target.checked) return;
  const targetHwnd = Number.parseInt(els.hwndInput.value.trim(), 10) || 0;
  const exePath = els.exeInput.value.trim();
  try {
    render(await invoke("confirm_target_checkbox", { targetHwnd, exePath }));
  } catch (err) {
    e.target.checked = false;
    els.errorText.textContent = String(err);
  }
});

els.btnUnlock.addEventListener("click", async () => {
  if (!invoke) return;
  render(await invoke("unlock_reset"));
});

refresh();
