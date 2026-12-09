# BT Auto-Hunt (Resident Behavior Tree)

The bundled **Maple Hunter Live** behavior runs as a resident behavior-tree loop
in-process (`ar-run` BT engine + `MapleHunterSensorPack`). It ships in the
installer under `targets/maple-hunter/` (profiles, trees, sequences, fixtures).
소비자 시작 경로는 Create 뷰 상단의 **Auto-hunt 헌트 카드**이고, 프로파일/트리 경로 입력과 수동 제어는 모든 화면에서 보이는 앱 footer의 **Auto-hunt (Behavior Tree) — Advanced** 패널에만 있습니다. 어느 쪽도 파일 경로를 입력할 필요가 없습니다.

## Flow

헌트 카드의 전원 토글(`Turn hunt on` / `Turn hunt off`, 실행 중 `commandPending`인 동안 비활성화) 한 번으로 단계별 안내를 따라갑니다. 카드에는 내장 프로파일(`Maple Hunter Live`), 잠긴 타깃(`Not locked yet` 또는 실행 파일명·HWND), 현재 FSM 상태에 맞는 힌트가 표시됩니다.

1. **Turn hunt on (S1IdleEditing)** — 내장 동작을 검증·로드(입력 없음)해 승인하고 FSM을 Sequence Saved(S5)로 이동합니다. 이 단계에서는 아직 잠그거나 시작하지 않으므로, 배너 안내대로 Target 단계로 이동합니다.
2. **Target step** — 게임 창을 선택해 잠급니다(S6TargetLocked). 승인만 마친 상태(S5)에서 전원을 켜면 "먼저 Target 단계에서 게임 창을 잠가 주세요" 안내가 표시되고 시작하지 않습니다.
3. **Turn hunt on (S6TargetLocked)** — fail-closed 게이트(`prepare_bt_runner`: S6 잠금, BT HWND가 잠긴 타깃과 일치 — 비어 있으면 잠긴 HWND를 채택, 드라이버 연결됨, 번들 로드 가능)를 통과해야만 `start_bt_loop`이 실행됩니다. 통과하지 못하면 사유가 화면에 표시됩니다. 시작되면 "Minimize & arm을 누르고, 게임 창을 클릭한 뒤 Caps Lock을 누르세요" 안내가 표시됩니다.
4. **Minimize & arm** → tray(S7ArmedTray). 게임 창에 포커스를 주고 물리 **Caps Lock**을 누르면 실행(S8RealtimeMotorLoop)됩니다. Caps Lock을 다시 누르면 일시정지/재개되고, **Esc** 또는 포커스 상실 시 모든 키를 해제하고 잠급니다(S9).
5. **Turn hunt off / Stop now** — 진행 중 동작 중단 신호, 방향키 해제, 커널 disarm, 루프 정지 후 S6(타깃 잠금 유지·무장 해제)로 복귀합니다. 재시작은 명시적 핸드오프와 물리 Caps Lock이 다시 필요합니다.

footer Advanced 패널의 `Review & approve built-in hunt`, `Prepare runner`, `Start hunt` 버튼도 같은 승인·준비·시작 명령을 경유하며, 경로를 직접 입력·저장(커스텀 프로파일/트리)할 수 있는 유일한 위치입니다.

While the BT runner is prepared/running it owns Caps Lock; the legacy one-shot sequence trigger stays silent, so one press never starts both paths.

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

- **"Driver unavailable" after install** — the PS/2 filter stack activates on reboot; reboot, then launch the app as administrator (the installer registers the `RUNASADMIN` flag on the app executable automatically). Diagnostics(footer)의 첫 실행 체크리스트(드라이버 연결 → 재부팅 후 재설치, 테스트 모드, 관리자 실행)도 함께 확인하세요.
- **Test mode on/off** — Diagnostics(footer)에서 현재 테스트서명 상태(On/Off/Unknown)와 토글(`Turn test mode on/off`)을 제공합니다. 끄면 재부팅 후 적용되고 테스터 서명 드라이버가 동작하지 않습니다. 다른 게임을 하기 전에 끄고, Adaptive Runner를 다시 쓸 때 켜세요. 테스트 모드 토글은 계정 밴과 무관한 별개 설정이며, 로드된 커널 필터 드라이버가 있는 동안 일부 안티치트 시스템이 게임을 차단하거나 제한할 수 있습니다.
- **Driver blocked at boot (CodeIntegrity 3004)** — tester-signed builds need test-signing on this machine (`bcdedit /set testsigning on`, Secure Boot off) or a production attestation-signed release (see `docs/ROADMAP.md` R3).
