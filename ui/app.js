const invoke = window.__TAURI__?.core?.invoke;
const listen = window.__TAURI__?.event?.listen;
const Channel = window.__TAURI__?.core?.Channel;

const $ = (id) => document.getElementById(id);
const els = {
  statePill: $("state-pill"),
  kernelBadge: $("kernel-badge"),
  kernelStatusText: $("kernel-status-text"),
  diagnosticDriver: $("diagnostic-driver"),
  armedBadge: $("armed-badge"),
  flowStatus: $("flow-status"),
  pageTitle: $("page-title"),
  pageSubtitle: $("page-subtitle"),
  progressNav: document.querySelector(".progress-nav"),
  statusBanner: $("status-banner"),
  statusMessage: $("status-message"),
  btnDismissBanner: $("btn-dismiss-banner"),
  intentForm: $("intent-form"),
  intentInput: $("intent-input"),
  btnExample: $("btn-example"),
  savedList: $("saved-list"),
  savedEmpty: $("saved-empty"),
  savedCount: $("saved-count"),
  seqMeta: $("seq-meta"),
  reviewTag: $("review-tag"),
  reviewStepCount: $("review-step-count"),
  stepList: $("step-list"),
  stepsEmpty: $("steps-empty"),
  missingSecretsBox: $("missing-secrets-box"),
  missingSecretsText: $("missing-secrets-text"),
  btnFixSecrets: $("btn-fix-secrets"),
  vaultDetails: $("vault-details"),
  secretAliasInput: $("secret-alias-input"),
  secretValueInput: $("secret-value-input"),
  btnStoreSecret: $("btn-store-secret"),
  btnDeleteSecret: $("btn-delete-secret"),
  windowSelect: $("window-select"),
  btnRefreshWindows: $("btn-refresh-windows"),
  selectedWindow: $("selected-window"),
  selectedWindowIcon: $("selected-window-icon"),
  selectedWindowTitle: $("selected-window-title"),
  selectedWindowExe: $("selected-window-exe"),
  hwndInput: $("hwnd-input"),
  exeInput: $("exe-input"),
  targetSelectionHint: $("target-selection-hint"),
  btnLockTarget: $("btn-lock-target"),
  runSequenceName: $("run-sequence-name"),
  runTargetName: $("run-target-name"),
  runTitle: $("run-title"),
  errorText: $("error-text"),
  btnAiMap: $("btn-ai-map"),
  btnReject: $("btn-reject"),
  btnApprove: $("btn-approve"),
  reviewActionHint: $("review-action-hint"),
  btnSave: $("btn-save"),
  btnArm: $("btn-arm"),
  btnUnlock: $("btn-unlock"),
  btProfileInput: $("bt-profile-input"),
  btTreeInput: $("bt-tree-input"),
  btnBtSave: $("btn-bt-save"),
  btnBtStart: $("btn-bt-start"),
  btnBtStop: $("btn-bt-stop"),
  btFsmBadge: $("bt-fsm-badge"),
  btnBtApprove: $("btn-bt-approve"),
  btnBtPrepare: $("btn-bt-prepare"),
  btStatus: $("bt-status"),
  btApproveHint: $("bt-approve-hint"),
  btPrepareHint: $("bt-prepare-hint"),
  btStartHint: $("bt-start-hint"),
  btFsmRaw: $("bt-fsm-raw"),
  bannerRetry: $("btn-banner-retry"),
  huntTarget: $("hunt-target"),
  huntStatus: $("hunt-status"),
  btnHuntPower: $("btn-hunt-power"),
  driverChecklist: $("driver-checklist"),
  checklistDriver: $("checklist-driver"),
  checklistTestmode: $("checklist-testmode"),
  testsigningState: $("testsigning-state"),
  btnTestmodeToggle: $("btn-testmode-toggle"),
  capslockLed: $("capslock-led"),
  uipiBadge: $("uipi-badge"),
  telNode: $("tel-node"),
  telCycle: $("tel-cycle"),
  telSweep: $("tel-sweep"),
  telTimers: $("tel-timers"),
  telXy: $("tel-xy"),
  telGuards: $("tel-guards"),
  telDriftLog: $("tel-drift-log"),
};

let btConfigCache = null;
// prepare_bt_runner 성공 시에만 true. snapshot에 prepared 정보가 없어 프론트가 추적한다.
let btPrepared = false;
let btPreparedHwnd = null;

function invalidateBtPrepared() {
  btPrepared = false;
  btPreparedHwnd = null;
}


const views = {
  create: $("view-create"),
  review: $("view-review"),
  target: $("view-target"),
  run: $("view-run"),
  error: $("view-error"),
};

const exampleIntent = `id: portal-login
name: Operator login
click 120,240,360,280 left
type operator
secret OPERATOR_PIN
key ENTER`;

const keyNames = {
  "0X01": "Escape",
  "0X0E": "Backspace",
  "0X0F": "Tab",
  "0X1C": "Enter",
  "0X39": "Space",
  "0X3A": "Caps Lock",
};

const recoveryMessages = {
  DriverConnectFailed: "The input driver couldn’t be reached. Make sure it is installed and running, then try unlocking again.",
  NonAdminPrivilege: "Adaptive Runner needs administrator permission to connect to the input driver. Restart the app as administrator, then try again.",
  PhysicalEscAbort: "You pressed Esc, so the emergency stop ended the run. No further input is being sent.",
  FocusLost: "The target app lost focus, so the run stopped to protect your other windows. Return to the target and set up again when ready.",
  IoctlFailure: "The connection to the input driver was interrupted. Check the driver connection before starting again.",
  ImeBlocked: "The target app’s input mode could not be verified. Switch to an English keyboard layout, then try again.",
};

let windowCache = [];
let currentSnap = null;
let renderedGroup = null;
let bannerTimer = null;
let commandPending = false;

let bannerRetryHandler = null;

function setBanner(message, kind = "info", action = null) {
  window.clearTimeout(bannerTimer);
  bannerRetryHandler = action?.handler || null;
  if (els.bannerRetry) {
    els.bannerRetry.classList.toggle("hidden", !action);
    if (action) els.bannerRetry.textContent = action.label || "다시 확인";
  }
  if (!message) {
    els.statusMessage.textContent = "";
    els.statusBanner.className = "banner hidden";
    return;
  }
  els.statusMessage.textContent = message;
  els.statusBanner.className = `banner${kind === "error" ? " banner-error" : ""}`;
  els.statusBanner.setAttribute("role", kind === "error" ? "alert" : "status");
  if (kind !== "error") {
    bannerTimer = window.setTimeout(() => setBanner(""), 4500);
  }
}

function parseHwnd(raw) {
  const clean = raw.trim();
  if (!clean) return 0;
  if (/^0x[0-9a-f]+$/i.test(clean)) {
    return Number.parseInt(clean.slice(2), 16) || 0;
  }
  if (!/^\d+$/.test(clean)) return 0;
  return Number.parseInt(clean, 10) || 0;
}

function exeName(path = "") {
  return path.split(/[/\\]/).pop() || path;
}

function stateGroup(state) {
  if (state === "S9ErrorLocked") return "error";
  if (["S3DraftReview", "S4ApprovedVisualCheck"].includes(state)) return "review";
  if (state === "S5SequenceSaved") return "target";
  if (["S6TargetLocked", "S7ArmedTray", "S8RealtimeMotorLoop"].includes(state)) return "run";
  return "create";
}

function renderProgress(group) {
  const order = ["create", "review", "target", "run"];
  const activeIndex = order.indexOf(group);
  document.querySelectorAll("[data-progress]").forEach((item) => {
    const index = order.indexOf(item.dataset.progress);
    item.classList.toggle("is-active", index === activeIndex);
    item.classList.toggle("is-complete", activeIndex > index);
    if (index === activeIndex) item.setAttribute("aria-current", "step");
    else item.removeAttribute("aria-current");
    item.querySelector(".step-number").textContent = activeIndex > index ? "✓" : String(index + 1);
  });
  document.querySelectorAll(".progress-line").forEach((line, index) => {
    line.classList.toggle("is-complete", activeIndex > index);
  });
}

function renderHeading(group, snap) {
  const headings = {
    create: ["Let’s get something done.", "Create a new automation or pick up one you’ve already saved.", "Ready to create"],
    review: ["A quick check, then you’re set.", "Review exactly what will happen before saving your automation.", "Review in progress"],
    target: ["One app. One clear target.", "Choose where your automation is allowed to run.", "Choose a target"],
    run: ["All set. You’re in control.", "Your automation is ready when you are.", "Ready to run"],
    error: ["Stopped for your safety.", "Nothing will run again until you explicitly unlock the app.", "Needs attention"],
  };
  const [title, subtitle, status] = headings[group];
  els.pageTitle.textContent = title;
  els.pageSubtitle.textContent = subtitle;
  els.flowStatus.textContent = status;
  const dot = document.createElement("span");
  dot.className = "status-dot";
  els.flowStatus.prepend(dot);
  els.flowStatus.className = `flow-status${snap.is_armed || group === "run" ? " is-ready" : group === "error" ? " is-warning" : ""}`;
}

function describeStep(line) {
  if (line === "TYPE ••••") {
    return { icon: "●", title: "Enter credential", detail: "Secure value from Windows Credential Manager" };
  }
  let match = line.match(/^TYPE "([\s\S]*)"$/);
  if (match) return { icon: "T", title: "Type text", detail: match[1] };

  match = line.match(/^KEY (0x[0-9A-F]+)$/i);
  if (match) {
    const code = match[1].toUpperCase();
    return { icon: "⌨", title: `Press ${keyNames[code] || "key"}`, detail: keyNames[code] ? "Keyboard input" : `Scan code ${match[1]}` };
  }

  match = line.match(/^CLICK (Left|Right) \[(-?\d+), (-?\d+), (-?\d+), (-?\d+)\]$/i);
  if (match) {
    return {
      icon: "↖",
      title: `${match[1].toLowerCase() === "left" ? "Left" : "Right"} click`,
      detail: `Inside the selected area (${match[2]}, ${match[3]}) – (${match[4]}, ${match[5]})`,
    };
  }

  match = line.match(/^WAIT (\d+)ms$/);
  if (match) {
    const duration = Number(match[1]);
    return { icon: "◷", title: "Wait", detail: duration >= 1000 ? `${(duration / 1000).toLocaleString()} seconds` : `${match[1]} milliseconds` };
  }
  return { icon: "→", title: "Run action", detail: line };
}

function renderSteps(steps) {
  els.stepList.replaceChildren();
  els.stepsEmpty.classList.toggle("hidden", steps.length > 0);
  for (const line of steps) {
    const action = describeStep(line);
    const li = document.createElement("li");
    const icon = document.createElement("span");
    icon.className = "action-icon";
    icon.setAttribute("aria-hidden", "true");
    icon.textContent = action.icon;
    const copy = document.createElement("div");
    copy.className = "action-copy";
    const title = document.createElement("strong");
    title.textContent = action.title;
    const detail = document.createElement("span");
    detail.textContent = action.detail;
    copy.append(title, detail);
    li.append(icon, copy);
    els.stepList.appendChild(li);
  }
  els.reviewStepCount.textContent = `${steps.length} ${steps.length === 1 ? "step" : "steps"}`;
}

function renderLibrary(saved) {
  const sequences = saved || [];
  els.savedList.replaceChildren();
  els.savedEmpty.classList.toggle("hidden", sequences.length > 0);
  els.savedList.classList.toggle("hidden", sequences.length === 0);
  els.savedCount.textContent = sequences.length
    ? `${sequences.length} ${sequences.length === 1 ? "automation" : "automations"} ready to use`
    : "Your reusable routines";

  for (const item of sequences) {
    const row = document.createElement("div");
    row.className = "saved-item";

    const load = document.createElement("button");
    load.type = "button";
    load.className = "saved-item-main";
    load.dataset.loadSaved = item.id;
    load.title = `Open ${item.name}`;
    const name = document.createElement("strong");
    name.textContent = item.name;
    const meta = document.createElement("span");
    meta.textContent = `${item.step_count} ${item.step_count === 1 ? "step" : "steps"} · Click to open`;
    load.append(name, meta);

    const remove = document.createElement("button");
    remove.type = "button";
    remove.className = "saved-delete";
    remove.dataset.deleteSaved = item.id;
    remove.dataset.savedName = item.name;
    remove.title = `Delete ${item.name}`;
    remove.setAttribute("aria-label", `Delete ${item.name}`);
    remove.innerHTML = '<svg viewBox="0 0 20 20" fill="none" aria-hidden="true"><path d="M4 6h12M8 6V3h4v3m-7 0 1 11h8l1-11M8.5 9v5m3-5v5" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/></svg>';
    row.append(load, remove);
    els.savedList.appendChild(row);
  }
}

function updateTargetSummary() {
  const hwnd = parseHwnd(els.hwndInput.value);
  const path = els.exeInput.value.trim();
  const selected = windowCache.find((w) => String(w.hwnd) === els.windowSelect.value);
  const valid = hwnd !== 0 && path.length > 0;
  els.selectedWindow.classList.toggle("hidden", !valid);
  els.btnLockTarget.disabled = commandPending || currentSnap?.state !== "S5SequenceSaved" || !valid;
  els.targetSelectionHint.textContent = valid ? "This window will be your only allowed target" : "Select an application window to continue";
  if (!valid) return;

  els.selectedWindowTitle.textContent = selected?.title || "Manually selected window";
  els.selectedWindowExe.textContent = `${exeName(path)} · HWND ${hwnd}`;
  els.selectedWindowIcon.textContent = (exeName(path).charAt(0) || "A").toUpperCase();
}

function btBlockers(snap) {
  const state = snap?.state;
  const ready = !!snap?.kernel_ready;
  return {
    approve: state !== "S1IdleEditing"
      ? (state === "S5SequenceSaved" ? "Already approved — lock the game window in Target."
        : state === "S9ErrorLocked" ? "Safety lock is active. Return to setup first."
        : "Finish the current step first, then approve.")
      : null,
    prepare: !ready ? "Driver not connected. Check the checklist in Diagnostics."
      : state === "S5SequenceSaved" ? "Approve done. Lock the game window in Target first."
      : state !== "S6TargetLocked" ? "Lock the target window (step 3) before preparing."
      : btPrepared ? "Runner is prepared. You can start the hunt."
      : null,
    start: state === "S8RealtimeMotorLoop" ? "Hunt is already running."
      : !btPrepared ? "Prepare the runner first (step above)."
      : !ready ? "Driver not connected. Check the checklist in Diagnostics."
      : null,
  };
}

function applyBtStepGates(snap) {
  if (!snap) return;
  if (btPrepared && (!snap.locked_target || String(snap.locked_target.hwnd) !== String(btPreparedHwnd))) {
    invalidateBtPrepared();
  }
  const blockers = btBlockers(snap);
  const pending = commandPending;
  const set = (btn, hint, reason) => {
    if (!btn) return;
    btn.disabled = pending || !!reason;
    btn.setAttribute("aria-describedby", hint?.id || "");
    if (hint) hint.textContent = pending ? "" : (reason || "");
  };
  set(els.btnBtApprove, els.btApproveHint, blockers.approve);
  set(els.btnBtPrepare, els.btPrepareHint, blockers.prepare);
  set(els.btnBtStart, els.btStartHint, blockers.start);
  if (els.btnBtSave) els.btnBtSave.disabled = pending;
  if (els.btnBtStop) els.btnBtStop.disabled = pending;
}

function render(snap) {
  if (!snap) return;
  currentSnap = snap;
  const group = stateGroup(snap.state);
  const isIdle = snap.state === "S1IdleEditing";
  const isMapping = snap.state === "S2AiMapping";
  const isReview = snap.state === "S3DraftReview";
  const isApproved = snap.state === "S4ApprovedVisualCheck";
  const isLocked = snap.state === "S6TargetLocked";

  for (const [name, view] of Object.entries(views)) view.classList.toggle("hidden", name !== group);
  els.progressNav.classList.toggle("hidden", group === "error");
  renderProgress(group);
  renderHeading(group, snap);
  if (renderedGroup !== null && renderedGroup !== group) {
    els.pageTitle.focus({ preventScroll: true });
  }
  renderedGroup = group;

  els.statePill.textContent = snap.state;
  els.kernelStatusText.textContent = snap.kernel_ready ? "Driver connected" : "Driver unavailable";
  els.kernelBadge.className = `connection-status ${snap.kernel_ready ? "is-connected" : "is-disconnected"}`;
  els.diagnosticDriver.textContent = snap.kernel_ready ? "Connected" : "Disconnected";
  els.armedBadge.textContent = snap.state === "S8RealtimeMotorLoop" ? "Running" : snap.is_armed ? "Armed" : "Disarmed";

  const steps = snap.masked_steps || [];
  renderSteps(steps);
  els.seqMeta.textContent = snap.sequence_id
    ? `${snap.sequence_name || snap.sequence_id} · Secrets always appear masked`
    : "Check each action before continuing.";
  els.reviewTag.textContent = isApproved ? "Approved" : "Draft";
  els.btnApprove.classList.toggle("hidden", !isReview);
  els.btnSave.classList.toggle("hidden", !isApproved);
  els.btnReject.classList.toggle("hidden", !isReview);
  els.reviewActionHint.textContent = isApproved
    ? "We’ll save the steps, never your secret values"
    : "Make sure everything looks right";

  const missing = snap.missing_secret_aliases || [];
  els.missingSecretsBox.classList.toggle("hidden", missing.length === 0 || !isApproved);
  if (missing.length > 0) {
    els.missingSecretsText.textContent = `Add ${missing.join(", ")} to Windows Credential Manager before saving.`;
    if (!els.secretAliasInput.value.trim()) els.secretAliasInput.value = missing[0];
    if (isApproved) els.vaultDetails.open = true;
  }

  renderLibrary(snap.saved_sequences);

  if (snap.locked_target) {
    els.hwndInput.value = String(snap.locked_target.hwnd);
    els.exeInput.value = snap.locked_target.exe_path;
  }

  if (els.huntTarget) {
    els.huntTarget.textContent = snap.locked_target
      ? `${exeName(snap.locked_target.exe_path)} · HWND ${snap.locked_target.hwnd}`
      : "Not locked yet";
  }
  if (els.btnHuntPower) {
    els.btnHuntPower.textContent = snap.state === "S8RealtimeMotorLoop" ? "Turn hunt off" : "Turn hunt on";
    els.btnHuntPower.disabled = commandPending;
  }
  if (els.huntStatus) {
    const huntHints = {
      S1IdleEditing: "Turn hunt on: we approve the built-in behavior, then you lock the game window.",
      S5SequenceSaved: "Approved. Choose and lock your game window in Target.",
      S6TargetLocked: "Target locked. Turn hunt on, then Minimize & arm.",
      S7ArmedTray: "Armed. Focus the game window and press Caps Lock.",
      S8RealtimeMotorLoop: "Hunting now. Caps Lock pauses/resumes; Esc stops.",
      S9ErrorLocked: "Stopped for safety. Unlock to return to setup.",
    };
    if (huntHints[snap.state]) els.huntStatus.textContent = huntHints[snap.state];
  }
  if (els.driverChecklist) {
    els.driverChecklist.classList.toggle("hidden", !!snap.kernel_ready);
  }
  if (els.checklistDriver) {
    els.checklistDriver.textContent = snap.kernel_ready ? "Connected" : "Disconnected";
  }
  els.runSequenceName.textContent = snap.sequence_name || snap.sequence_id || "—";
  els.runTargetName.textContent = snap.locked_target ? exeName(snap.locked_target.exe_path) : "—";
  els.errorText.textContent = recoveryMessages[snap.last_error] || "No input is being sent. Unlock to return to setup.";

  els.btnAiMap.disabled = commandPending || !isIdle || isMapping;
  els.btnAiMap.querySelector("span").textContent = isMapping ? "Creating preview…" : "Create preview";
  els.intentInput.disabled = !isIdle;
  els.btnExample.disabled = !isIdle;
  els.btnReject.disabled = commandPending || !isReview;
  els.btnApprove.disabled = commandPending || !isReview;
  els.btnSave.disabled = commandPending || !isApproved || missing.length > 0;
  els.btnArm.disabled = commandPending || !isLocked;
  els.btnUnlock.disabled = commandPending || snap.state !== "S9ErrorLocked";

  if (snap.state === "S8RealtimeMotorLoop") {
    els.runTitle.textContent = "Your automation is running.";
  } else if (snap.state === "S7ArmedTray") {
    els.runTitle.textContent = "Adaptive Runner is armed.";
  } else {
    els.runTitle.textContent = "You’re ready to run.";
  }

  updateTargetSummary();
  applyBtStepGates(snap);
}

function setBusy(button, busy) {
  if (!button) return;
  if (busy) button.setAttribute("aria-busy", "true");
  else button.removeAttribute("aria-busy");
}

async function runCommand(cmd, args = {}, successMsg = "", button = null) {
  if (!invoke) {
    setBanner("Open Adaptive Runner in the desktop app to use this action.", "error");
    return null;
  }
  if (commandPending) return null;
  commandPending = true;
  setBusy(button, true);
  if (button) button.disabled = true;
  try {
    const snap = await invoke(cmd, args);
    render(snap);
    if (successMsg) setBanner(successMsg);
    return snap;
  } catch (err) {
    setBanner(mapCommandError(err), "error", retryForError(err));
    return null;
  } finally {
    commandPending = false;
    setBusy(button, false);
    render(currentSnap);
  }
}

async function refreshWindows() {
  if (!invoke || commandPending) return;
  els.btnRefreshWindows.setAttribute("aria-busy", "true");
  els.btnRefreshWindows.disabled = true;
  try {
    windowCache = (await invoke("list_windows")) || [];
    const selectedValue = els.windowSelect.value;
    els.windowSelect.innerHTML = '<option value="">Choose an open window…</option>';
    for (const w of windowCache) {
      const opt = document.createElement("option");
      opt.value = String(w.hwnd);
      opt.textContent = `${w.title || "Untitled window"} — ${exeName(w.exe_path)}`;
      els.windowSelect.appendChild(opt);
    }
    if (windowCache.some((w) => String(w.hwnd) === selectedValue)) els.windowSelect.value = selectedValue;
    if (windowCache.length === 0) {
      const opt = document.createElement("option");
      opt.disabled = true;
      opt.textContent = "No visible windows found";
      els.windowSelect.appendChild(opt);
    }
  } catch (err) {
    setBanner(`We couldn’t list your open windows. ${String(err)}`, "error");
  } finally {
    els.btnRefreshWindows.removeAttribute("aria-busy");
    els.btnRefreshWindows.disabled = false;
  }
}

els.btnDismissBanner.addEventListener("click", () => setBanner(""));
els.bannerRetry?.addEventListener("click", async () => {
  if (!bannerRetryHandler || commandPending) return;
  const handler = bannerRetryHandler;
  els.bannerRetry.disabled = true;
  try { await handler(); }
  finally { els.bannerRetry.disabled = false; }
});

els.intentForm.addEventListener("submit", (event) => {
  event.preventDefault();
  const rawIntent = els.intentInput.value.trim();
  if (!rawIntent) {
    setBanner("Add at least one action to create your preview.", "error");
    els.intentInput.focus();
    return;
  }
  runCommand("map_intent_draft", { rawIntent }, "Preview created. Review each step before approving.", els.btnAiMap);
});

els.btnExample.addEventListener("click", () => {
  els.intentInput.value = exampleIntent;
  els.intentInput.focus();
});

els.savedList.addEventListener("click", (event) => {
  const loadButton = event.target.closest("[data-load-saved]");
  if (loadButton) {
    const id = loadButton.dataset.loadSaved;
    runCommand("load_saved_sequence", { id }, "Saved automation opened. Review it, then choose a target.", loadButton);
    return;
  }
  const deleteButton = event.target.closest("[data-delete-saved]");
  if (deleteButton) {
    const id = deleteButton.dataset.deleteSaved;
    const name = deleteButton.dataset.savedName || id;
    if (!window.confirm(`Delete “${name}”? This can’t be undone.`)) return;
    runCommand("delete_saved_sequence", { id }, `“${name}” was deleted.`, deleteButton);
  }
});

els.btnReject.addEventListener("click", () => {
  runCommand("reject_draft", {}, "Draft closed. You can edit your steps and try again.", els.btnReject);
});

els.btnApprove.addEventListener("click", () => {
  runCommand("approve_sequence", {}, "Steps approved. Check your credentials, then save.", els.btnApprove);
});

els.btnFixSecrets.addEventListener("click", () => {
  els.vaultDetails.open = true;
  els.secretValueInput.focus();
});

els.btnStoreSecret.addEventListener("click", async () => {
  const alias = els.secretAliasInput.value.trim().toUpperCase();
  const secret = els.secretValueInput.value;
  if (!/^[A-Z0-9_-]+$/.test(alias)) {
    setBanner("Use letters, numbers, underscores, or hyphens for the credential name.", "error");
    els.secretAliasInput.focus();
    return;
  }
  if (!secret) {
    setBanner("Enter the secret value you want to store.", "error");
    els.secretValueInput.focus();
    return;
  }
  els.secretValueInput.value = "";
  const snap = await runCommand("store_keyring_secret", { alias, secret }, `${alias} is securely stored on this device.`, els.btnStoreSecret);
  if (snap) els.secretAliasInput.value = alias;
});

els.btnDeleteSecret.addEventListener("click", () => {
  const alias = els.secretAliasInput.value.trim().toUpperCase();
  if (!alias) {
    setBanner("Enter the credential name you want to remove.", "error");
    return;
  }
  if (!window.confirm(`Remove ${alias} from Windows Credential Manager? Automations using it will need the credential added again.`)) return;
  runCommand("delete_keyring_secret", { alias }, `${alias} was removed.`, els.btnDeleteSecret);
});

els.btnSave.addEventListener("click", () => {
  runCommand("save_sequence", {}, "Automation saved. Now choose its target window.", els.btnSave);
});

els.btnRefreshWindows.addEventListener("click", refreshWindows);
els.windowSelect.addEventListener("change", () => {
  const selected = windowCache.find((w) => String(w.hwnd) === els.windowSelect.value);
  if (!selected) {
    els.hwndInput.value = "";
    els.exeInput.value = "";
  } else {
    els.hwndInput.value = String(selected.hwnd);
    els.exeInput.value = selected.exe_path;
  }
  updateTargetSummary();
});
els.hwndInput.addEventListener("input", updateTargetSummary);
els.exeInput.addEventListener("input", updateTargetSummary);

els.btnLockTarget.addEventListener("click", () => {
  const targetHwnd = parseHwnd(els.hwndInput.value);
  const exePath = els.exeInput.value.trim();
  if (!targetHwnd || !exePath) {
    setBanner("Choose a valid window before continuing.", "error");
    return;
  }
  runCommand("confirm_target_checkbox", { targetHwnd, exePath }, "Target locked. Your automation is ready to run.", els.btnLockTarget);
});

els.btnArm.addEventListener("click", () => {
  runCommand("arm_and_minimize", {}, "", els.btnArm);
});


function describeFsmBadge(frame) {
  const raw = String(frame?.fsm_state || "");
  if (raw.includes("RUNNING")) return { text: "실행 중", cls: "is-running" };
  if (raw.includes("PAUSED")) return { text: "일시정지됨 — Caps Lock을 눌러 재개", cls: "is-paused" };
  if (raw.includes("ARMED")) return { text: "대기 중 — 게임 창을 클릭하고 Caps Lock을 누르세요", cls: "is-armed" };
  if (raw.includes("LOCKED") || frame?.uipi_alarm) return { text: "차단됨 — 안전 잠금/권한을 확인하세요", cls: "is-blocked" };
  if (raw === "S1" || raw === "") return { text: "준비 안 됨 — 승인·잠금·준비를 마치세요", cls: "" };
  return { text: "확인 중", cls: "" };
}

function renderTelemetry(frame) {
  if (!frame) return;
  if (els.btFsmBadge) {
    const view = describeFsmBadge(frame);
    els.btFsmBadge.textContent = view.text;
    els.btFsmBadge.className = view.cls;
  }
  if (els.btFsmRaw) els.btFsmRaw.textContent = frame.fsm_state || "—";
  if (els.capslockLed) els.capslockLed.textContent = frame.capslock_on ? "CAPS ON" : "CAPS OFF";
  if (els.uipiBadge) els.uipiBadge.classList.toggle("hidden", !frame.uipi_alarm);
  if (els.telNode) els.telNode.textContent = frame.active_node || "-";
  if (els.telCycle) els.telCycle.textContent = String(frame.cycle);
  if (els.telSweep) els.telSweep.textContent = `${frame.loot_elapsed_ms} / 95000 ms`;
  if (els.telTimers) {
    els.telTimers.textContent = `${frame.fountain_due ? "ready" : "waiting"} / ${frame.burst_due ? "ready" : "waiting"}`;
  }
  if (els.telXy) els.telXy.textContent = `${frame.player_x}, ${frame.player_y}`;
  if (els.telGuards) {
    els.telGuards.textContent = `${frame.rune_detected ? "rune" : "normal"} / ${frame.modal_detected ? "modal" : "normal"}`;
  }
  if (els.telDriftLog && frame.cycle > 0) {
    const li = document.createElement("li");
    li.textContent = `#${frame.cycle} [${frame.fsm_state}] node=${frame.active_node || "-"} pred=${frame.predicted_ms}ms obs=${frame.observed_state} drift=${frame.drift_ms}ms`;
    els.telDriftLog.prepend(li);
    while (els.telDriftLog.children.length > 8) {
      els.telDriftLog.removeChild(els.telDriftLog.lastChild);
    }
  }
}

async function saveBtConfig() {
  if (!invoke) return null;
  const nextCfg = {
    hwnd: btConfigCache?.hwnd || els.hwndInput?.value.trim() || null,
    profile_path: els.btProfileInput.value.trim(),
    tree_path: els.btTreeInput.value.trim(),
    platform_root: btConfigCache?.platform_root || "",
    seed: btConfigCache?.seed || 4000,
  };
  try {
    btConfigCache = await invoke("set_bt_config", { config: nextCfg });
    setBanner("Hunt settings saved.", "ok");
    return btConfigCache;
  } catch (err) {
    setBanner(mapCommandError(err), "error", retryForError(err));
    return null;
  }
}

async function runBtStep(button, fn) {
  if (!invoke || commandPending) return null;
  commandPending = true;
  setBusy(button, true);
  applyBtStepGates(currentSnap);
  try { return await fn(); }
  catch (err) { setBanner(mapCommandError(err), "error", retryForError(err)); return null; }
  finally {
    commandPending = false;
    setBusy(button, false);
    applyBtStepGates(currentSnap);
  }
}

els.btnBtSave?.addEventListener("click", () => runBtStep(els.btnBtSave, async () => { await saveBtConfig(); }));
els.btnBtApprove?.addEventListener("click", () => runBtStep(els.btnBtApprove, async () => {
  await saveBtConfig();
  const snap = await invoke("approve_builtin_behavior", {
    profilePath: els.btProfileInput.value.trim() || null,
    treePath: els.btTreeInput.value.trim() || null,
  });
  invalidateBtPrepared();
  if (snap) render(snap);
  if (els.btStatus) els.btStatus.textContent = "Approved — now choose and lock the target window.";
  setBanner("Built-in hunt behavior approved. Choose your game window in Target.", "ok");
}));
els.btnBtPrepare?.addEventListener("click", () => runBtStep(els.btnBtPrepare, async () => {
  const msg = await invoke("prepare_bt_runner");
  const locked = currentSnap?.locked_target;
  if (currentSnap?.state === "S6TargetLocked" && locked) {
    btPrepared = true;
    btPreparedHwnd = locked.hwnd;
  }
  if (els.btStatus) els.btStatus.textContent = msg;
  setBanner(msg, "ok");
}));
els.btnBtStart?.addEventListener("click", () => runBtStep(els.btnBtStart, async () => {
  const msg = await invoke("start_bt_loop");
  setBanner(msg, "ok");
}));
els.btnBtStop?.addEventListener("click", () => runBtStep(els.btnBtStop, async () => {
  await invoke("stop_bt_loop");
  invalidateBtPrepared();
  setBanner("Hunt stopped and all held keys were released.", "info");
}));


function mapCommandError(err) {
  const raw = String(err ?? "");
  const low = raw.toLowerCase();
  if (
    low.includes("driver handle invalid") ||
    low.includes("driver not connected") ||
    low.includes("driverconnectfailed") ||
    low.includes("fail-closed: arhidfilter")
  ) {
    return "드라이버에 연결할 수 없습니다. 관리자 권한으로 실행했는지, 설치 후 재부팅했는지 확인하세요.";
  }
  if (low.includes("lock the target first") || low.includes("target lock required")) {
    return "먼저 Target 단계에서 게임 창을 잠가 주세요.";
  }
  if (low.includes("does not match locked target")) {
    return "선택한 창과 잠긴 창이 다릅니다. 같은 창을 잠근 뒤 다시 시도하세요.";
  }
  if (low.includes("bcdedit failed")) {
    return "Windows 설정을 바꾸지 못했습니다. 앱을 관리자 권한으로 실행 중인지 확인하세요.";
  }
  if (low.includes("not found:") && (low.includes("profile") || low.includes("tree") || low.includes("hunt"))) {
    return "번들 사냥 파일이 없습니다. 앱을 다시 설치해 주세요.";
  }
  if (low.includes("return to setup")) {
    return "먼저 Return to setup으로 초기화한 뒤 다시 시도하세요.";
  }
  return raw;
}

function retryForError(err) {
  const raw = String(err ?? "").toLowerCase();
  const driverish =
    raw.includes("driver handle invalid") || raw.includes("driver not connected") ||
    raw.includes("driverconnectfailed") || raw.includes("fail-closed") ||
    raw.includes("bcdedit failed") || raw.includes("devicenotfound");
  if (!driverish) return null;
  return { label: "드라이버 다시 확인", handler: retryDriverChecklist };
}

async function retryDriverChecklist() {
  if (!invoke || commandPending) return;
  commandPending = true;
  try {
    const snap = await invoke("get_snapshot");
    render(snap);
    await refreshTestsigning();
    const diag = $("diagnostics");
    if (diag) diag.open = true;
    if (snap.kernel_ready) setBanner("드라이버에 다시 연결됐습니다. 준비 단계를 이어서 진행하세요.", "ok");
    else setBanner("아직 드라이버에 연결되지 않았습니다. 관리자 실행·재부팅·테스트서명을 확인하세요.", "error", retryForError("driver not connected"));
  } catch (err) {
    setBanner(mapCommandError(err), "error", retryForError(err));
  } finally {
    commandPending = false;
    applyBtStepGates(currentSnap);
  }
}

async function setHuntPower(on) {
  if (!invoke) return;
  if (!on) {
    try {
      await invoke("stop_bt_loop");
      setBanner("사냥이 정지되고 무장이 해제됐습니다. 창은 잠긴 상태로 남아 있습니다.", "info");
    } catch (err) {
      setBanner(mapCommandError(err), "error", retryForError(err));
    }
    return;
  }
  try {
    await saveBtConfig();
    const state = currentSnap?.state;
    if (state === "S1IdleEditing") {
      const snap = await invoke("approve_builtin_behavior", { profilePath: null, treePath: null });
      if (snap) render(snap);
      setBanner("내장 사냥 동작이 승인됐습니다. Target 단계에서 게임 창을 잠가 주세요.", "ok");
      return;
    }
    if (state === "S5SequenceSaved") {
      setBanner("먼저 Target 단계에서 게임 창을 잠가 주세요.", "info");
      return;
    }
    const prepMsg = await invoke("prepare_bt_runner");
    const msg = await invoke("start_bt_loop");
    if (els.huntStatus) {
      els.huntStatus.textContent = "사냥 루프가 켜졌습니다. Minimize & arm을 누르고, 게임 창을 클릭한 뒤 Caps Lock을 누르세요.";
    }
    setBanner(`${prepMsg} ${msg}`, "ok");
  } catch (err) {
    setBanner(mapCommandError(err), "error", retryForError(err));
  }
}


els.btnHuntPower?.addEventListener("click", () => {
  const running = currentSnap?.state === "S8RealtimeMotorLoop";
  setHuntPower(!running);
});

let testsigningCache = null;

async function refreshTestsigning() {
  if (!invoke) return;
  try {
    testsigningCache = await invoke("get_testsigning_state");
    if (els.testsigningState) els.testsigningState.textContent = testsigningCache ? "On" : "Off";
    if (els.checklistTestmode) els.checklistTestmode.textContent = testsigningCache ? "On" : "Off";
    if (els.btnTestmodeToggle) {
      els.btnTestmodeToggle.textContent = testsigningCache ? "Turn test mode off" : "Turn test mode on";
    }
  } catch (_) {
    if (els.testsigningState) els.testsigningState.textContent = "Unknown";
  }
}

els.btnTestmodeToggle?.addEventListener("click", async () => {
  if (!invoke || testsigningCache === null) return;
  const enabling = !testsigningCache;
  const message = enabling
    ? "Turn Windows test mode ON? Takes effect after reboot. Required for the tester-signed Adaptive Runner driver."
    : "Turn Windows test mode OFF? Takes effect after reboot. The Adaptive Runner driver will not load afterwards until test mode is on again — use this before playing other games.";
  if (!window.confirm(message)) return;
  try {
    const result = await invoke("set_testsigning", { enabled: enabling });
    setBanner(result, "ok");
    await refreshTestsigning();
  } catch (err) {
    setBanner(mapCommandError(err), "error", retryForError(err));
  }
});

els.btnUnlock.addEventListener("click", () => {
  runCommand("unlock_reset", {}, "Unlocked. You can safely create a new automation.", els.btnUnlock);
});

async function bootstrap() {
  if (listen) {
    try {
      await listen("fsm-update", (event) => {
        if (event?.payload) render(event.payload);
      });
    } catch (err) {
      console.warn("Could not subscribe to application updates", err);
    }
  }
  if (invoke) {
    try {
      render(await invoke("get_snapshot"));
      await refreshWindows();
      await refreshTestsigning();
      try {
        btConfigCache = await invoke("get_bt_config");
        if (els.btProfileInput) els.btProfileInput.value = btConfigCache.profile_path || "";
        if (els.btTreeInput) els.btTreeInput.value = btConfigCache.tree_path || "";
      } catch (_) {}
      try {
        await invoke("preview_builtin_behavior");
        if (els.btStatus) els.btStatus.textContent = "Built-in hunt bundle ready.";
      } catch (e) {
        if (els.btStatus) els.btStatus.textContent = `Built-in hunt unavailable: ${e}`;
      }
      if (Channel) {
        const ch = new Channel();
        ch.onmessage = (frame) => renderTelemetry(frame);
        try {
          await invoke("subscribe_telemetry", { channel: ch });
        } catch (_) {}
      }
    } catch (err) {
      setBanner(`We couldn’t load Adaptive Runner. ${String(err)}`, "error");
    }
  } else {
    render({
      state: "S1IdleEditing",
      is_armed: false,
      kernel_ready: false,
      masked_steps: [],
      missing_secret_aliases: [],
      saved_sequences: [],
      locked_target: null,
      last_error: null,
    });
  }
}

bootstrap();
