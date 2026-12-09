# BT Auto-Hunt (Resident Behavior Tree)

The bundled **Maple Hunter Live** behavior runs as a resident behavior-tree loop
in-process (`ar-run` BT engine + `MapleHunterSensorPack`). It ships in the
installer under `targets/maple-hunter/` (profiles, trees, sequences, fixtures)
and is selected from the **Auto-hunt (Advanced)** panel in the app footer (visible on every screen) — no file paths to type.

## Flow

1. **Review & approve built-in hunt** — validates the bundled profile/tree
   (dry load, no input emitted) and walks the FSM to Sequence Saved (S5).
2. **Target step** — pick the game window and lock it (S6).
3. **Prepare runner** — fail-closed gate: S6 lock, BT HWND must match the
   locked target (empty adopts the locked HWND), driver connected, bundle
   loadable. Anything else is rejected with the reason on screen.
4. **Minimize & arm** → tray (S7). Focus the game window and press the
   physical **Caps Lock** to run (S8). Press Caps Lock again to pause/resume;
   **Esc** or focus loss releases all held keys and locks (S9).
5. **Stop now** — signals in-flight work to abort, releases directional keys,
   disarms the kernel, stops the loop, and returns to S6 (target locked,
   disarmed) for a deliberate restart.

While the BT runner is prepared/running it owns Caps Lock; the legacy one-shot
sequence trigger stays silent, so one press never starts both paths.

## Data layout

| Location | Contents |
|---|---|
| `targets/maple-hunter/profiles/` | `maple-hunter.live.profile.json` (default), `maple-hunter.profile.json` |
| `targets/maple-hunter/trees/` | `maple-hunter.live.bt.json` (default), `maple-hunter.bt.json` |
| `targets/maple-hunter/sequences/` | atomic `ActionSequenceV1` blocks referenced by the trees |
| `targets/maple-hunter/fixtures/` | sensor-pack fixtures (offline tests) |

At install the layout is preserved under the application directory; default
paths are resolved by walking up from the executable looking for
`targets/maple-hunter/profiles`. `AR_PLATFORM_HOME` overrides the root (dev
monorepo layout). Custom profiles/trees can still be entered in the Advanced
path fields and saved.

## Telemetry

The Advanced panel shows the Dual-Truth frame: FSM badge, Caps Lock state,
active node, cycle, loot-sweep timer, skill timers, player position, guard
flags (rune/modal), and a drift log (predicted vs observed ms).

## Safety invariants

- Physical Caps Lock is the only S7 → S8 transition; Esc/focus-loss abort.
- No `SendInput` fallback — input goes through the KMDF driver or not at all.
- Stop releases directional keys (KeyUp for all four directions) before disarm.
- Secrets stay masked; the BT path never touches secret material.

## Troubleshooting

- **"Driver unavailable" after install** — the PS/2 filter stack activates on
  reboot; reboot, then launch the app as administrator (the installer sets the
  RunAsAdmin flag automatically).
- **Test mode on/off** — Diagnostics (footer) shows the current test-signing state with a toggle. Turning it off takes effect after reboot and disables the tester-signed driver; use it before playing other games and turn it back on for Adaptive Runner.
- **Driver blocked at boot (CodeIntegrity 3004)** — tester-signed builds need
  test-signing on this machine (`bcdedit /set testsigning on`, Secure Boot off)
  or a production attestation-signed release (see `docs/ROADMAP.md` R3).
