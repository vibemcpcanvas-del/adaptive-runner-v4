# R2 Live Verification Script — BT Auto-Hunt 실기기 검증

> 기준: 클라우드 워킹 카피 `tauri.conf.json` 버전 **4.4.22**, `docs/ROADMAP.md` R1.1–R1.6 + R2, `docs/BT-AUTOHUNT.md`, `PRODUCT-DESIGN-RESEARCH.md` §3 성공 지표, `src-tauri/src/lib.rs`·`bt_runtime.rs`·`state_machine.rs` 실제 흐름.
> 주의: **Phase 10 acceptance 별도 파일은 저장소에 없음.** 아래 판정 기준은 ROADMAP R1 표(6개 행위)와 R2 항목을 대조 기준으로 사용한다(없는 8개 항목을 만들어내지 않음).

## 1. 사전 조건 (Preconditions) — 하나라도 FAIL이면 라이브 실행 중단

관리자 권한 PowerShell에서 실행하고, 출력을 그대로 기록한다.

```powershell
# 1) 관리자 권한 여부 (S-1-5-32-544 포함 = True)
([Security.Principal.WindowsPrincipal][Security.Principal.Identity]::GetCurrentPrincipal()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
whoami /groups | findstr /C:"S-1-5-32-544"

# 2) 설치 버전 확인 (두 방법 중 하나라도 4.4.x 확인, 실제 값 기록)
Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*','HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*' -ErrorAction SilentlyContinue |
  Where-Object DisplayName -like '*Adaptive Runner*' | Select-Object DisplayName, DisplayVersion
(Get-Item 'C:\Program Files\Adaptive Runner v4\adaptive-runner-v4.exe' -ErrorAction SilentlyContinue).VersionInfo.FileVersion

# 3) 앱에 관리자 자동실행 플래그가 등록됐는지 (설치 프로그램이 AppCompatFlags\Layers 에 RUNASADMIN 설정)
reg query "HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers" /v "C:\Program Files\Adaptive Runner v4\adaptive-runner-v4.exe"

# 4) 테스트서명 상태 (테스터 빌드는 Yes + Secure Boot 꺼짐이 필수)
bcdedit /enum "{current}" | findstr /C:"testsigning"
Confirm-SecureBootUEFI        # 기대값: False (True면 테스터 드라이버 로드 불가 → R2 중단, ROADMAP R3 영역)

# 5) 드라이버 서비스 상태
sc.exe query ArHidFilter      # 기대값: STATE : 4 RUNNING
sc.exe qc ArHidFilter

# 6) UpperFilters 등록 (키보드/마우스 양쪽, ArHidFilter가 kbdclass/mouclass 앞에 있어야 함)
reg query "HKLM\SYSTEM\CurrentControlSet\Control\Class\{4D36E96B-E325-11CE-BFC1-08002BE10318}" /v UpperFilters
reg query "HKLM\SYSTEM\CurrentControlSet\Control\Class\{4D36E78C-E325-11CE-BFC1-08002BE10318}" /v UpperFilters

# 7) 디바이스 열림 확인 — ar-drvctl (설치본에 미동봉이므로 PATH/개발 빌드 경로에서 실행)
Get-Command ar-drvctl.exe -ErrorAction SilentlyContinue
& "<repo>\target\release\ar-drvctl.exe" status --strict
# 기대 JSON: "ready":true, "device_openable":true, "service_registered":true, "access_denied":false,
#            "device_path":"\\.\ArHidFilter", "service_name":"ArHidFilter"
```

| 확인 항목 | PASS 기준 | FAIL 시 조치 |
|---|---|---|
| 관리자 권한 | `True` / 그룹 포함 | 관리자 PowerShell로 재실행. 앱 단독 실행 시 설치 프로그램이 등록한 자동 승격 확인 |
| 설치 버전 | 기록한 버전이 검증 대상 빌드와 일치 | 재설치 후 재부팅 |
| 테스트서명 | `testsigning Yes`, Secure Boot `False` | 앱 Diagnostics의 Test mode 토글 ON → 재부팅 |
| 서비스 | `ArHidFilter` RUNNING | 재부팅 후 재확인. 그래도 안 되면 R2 중단 |
| 디바이스 | `ready:true` (관리자에서 실행해야 `access_denied:false`) | 비관리자면 `access_denied:true`가 정상 — 권한 문제로 기록하고 관리자에서 재실행 |
| UpperFilters | 양쪽 클래스에 `ArHidFilter` 존재 | 설치 프로그램 재실행 또는 제거 후 재설치 |

게임 창 사전 조건도 기록한다: 번들 프로파일(`maple-hunter.live.profile.json`)은 **제목 `MapleStory` 포함, 1366×768, DPI 96**을 기대한다. 실제 게임 창 크기/DPI가 다르면 해상도·DPI 가드(P0)로 중단될 수 있으므로, 시작 전에 실제 값을 기록해 둔다.

**Caps Lock 정렬 경고 (전 단계 공통):** 앱은 물리 Caps Lock 토글 상태를 그대로 추종한다. 시작 전에 Caps Lock LED가 **꺼진 상태**인지 확인하고, 꺼져 있지 않으면 한 번 눌러 끈다. 잘못 정렬하면 무장(S7) 뒤 첫 눌림이 OFF 간선이 되어 시작이 아니라 일시정지가 된다.

## 2. Happy Path (H1–H8) — 단계마다 FSM·증거를 기록

화면 판독 참고: Diagnostics의 **Engine state**가 정확한 S0–S9를 표시한다. Advanced 패널의 BT 배지는 S1–S6을 전부 `S1`로 축약 표시하므로(`S7 PAUSED`/`S7 ARMED`, `S8 RUNNING`, `S9 LOCKED`만 구분), S0–S6 확인은 Engine state로 한다. 실행 중(S8)에는 트레이에서 앱 창을 복원하지 않는다 — 포커스가 게임에서 앱으로 넘어가면 그 자체가 포커스 상실(S9) 사유다. 텔레메트리 수치는 정지·일시정지 후 복원하여 마지막 프레임으로 기록한다.

| 단계 | 조작 | 기대 FSM | 기대 화면/배너·증거 |
|---|---|---|---|
| H1 부팅 | 앱 실행 (관리자 자동 승격) | S0 → **S1IdleEditing** (드라이버 연결 시). 실패 시 S9 + `DriverConnectFailed`/`NonAdminPrivilege` | Engine state, Diagnostics의 Driver·Test mode·Input(Disarmed) |
| H2 승인 | Advanced → **Review & approve built-in hunt** (또는 첫 화면 Turn hunt on) | S1 → S4 → **S5SequenceSaved** (S4는 통과 상태라 화면에 오래 안 보일 수 있음) | `bt-status`: "Approved — now choose and lock the target window." / 배너 "Built-in hunt behavior approved…" 입력은 아직 발생하지 않음 |
| H3 타깃 잠금 | Target 단계에서 실제 게임 창 선택 후 잠금 체크 | S5 → **S6TargetLocked**, Input 여전히 Disarmed | 잠긴 exe 경로·HWND, hunt-status: "Target locked. Turn hunt on, then Minimize & arm." |
| H4 준비 | Advanced → **Prepare runner** | **S6 유지** (전이가 아니라 게이트 통과 + 내부 prepared HWND만 설정됨) | `bt-status` 원문: "BT runner prepared for {exe} (0x{HWND}). Minimize & arm, focus the target window, then press Caps Lock." |
| H5 루프 기동 | Advanced → **Start hunt** (내부에서 Prepare 재실행 후 루프 스레드 시작) | **S6 유지**, 루프만 켜짐 | 배너 "BT loop started". 아직 게임 입력 없음. `prepared`가 없으면 여기서 거부됨 |
| H6 무장 | **Minimize & arm** | S6 → **S7ArmedTray**, 커널 armed=true, 앱 창이 트레이로 숨음 | hunt-status: "Armed. Focus the game window and press Caps Lock." Armed 배지 |
| H7 시작 | 게임 창 클릭(포커스) → 물리 **Caps Lock 1회** | S7 → **S8RealtimeMotorLoop**, paused=false, Caps Lock LED ON | BT 배지 `S8 RUNNING`. 게임 캐릭터가 실제로 이동/행동하기 시작. H5 루프가 이제 사이클을 돔 |
| H8 관측 | 3–5분 방치(손 떼고 관찰) | **S8 유지** | 텔레메트리: Cycle 증가(프로파일 `loop_interval_ms=3000`이라 약 3초 간격), Node, Position `(x,y)`, Guards `rune=false modal=false`, `predicted_ms≈3000`, `drift_ms`(observed−predicted) 기록, Loot sweep 타이머. 룬/모달이 실제로 나타나면 그 사이클에서 입력이 멈추고 S9로 안전 잠금되는지 관찰 (P0/P1 가드) |

**H9 일시정지/재개:** Caps Lock 다시 누름 → 키 4방향(←→↑↓) KeyUp 해제 + S8 → **S7 PAUSED**(armed는 유지, 루프 동결, 캐릭터 정지). Caps Lock 재누름 → 포커스가 여전히 게임 창일 때만 S7 → **S8 RUNNING** 재개. 포커스가 다른 창이면 재개 대신 S9 잠금(아래 N2 참조).

**H10 정상 정지:** Caps Lock으로 일시정지(S7) → 트레이에서 앱 복원(복원 자체가 S7 → S6 전이를 일으키므로 기록) → Advanced **Stop now** (또는 Turn hunt off). 내부 처리: 중단 신호 + prepared 해제 + 방향키 해제 + 커널 disarm. 기대 상태 **S6TargetLocked, Disarmed** — 잠금은 유지되고, 재시작하려면 H4 Prepare부터 다시 거쳐야 한다. 배너: "Hunt stopped and all held keys were released."

## 3. 음성 케이스 (Negative)

각 케이스 후에는 Caps Lock LED를 꺼진 상태로 되돌리고, 상태가 S9면 N5의 Unlock 절차를 거쳐야 다음 케이스로 진행할 수 있다.

**N1. 무장 전 Caps Lock** — H6 전에(예: S6에서, Prepare만 끝난 상태) 게임 창에 포커스를 두고 Caps Lock을 누른다.
기대: **FSM 변화 없음(S8 진입 금지), 게임에 사냥 입력 없음.** 컨트롤러의 paused/Caps Lock 표시는 토글될 수 있으나 루프는 S8이 아니라 사이클을 돌지 않는다. 레거시 일회성 시퀀스도 함께 시작되지 않아야 한다(R1.5: BT가 준비되면 Caps Lock 소유권이 BT에 귀속). FAIL: 캐릭터가 움직이거나 Cycle이 증가함. 케이스 후 LED 토글을 원위치(짝수 회)시키고 H6부터 재개한다 — 정렬이 어긋나면 H7이 실패로 오인된다.

**N2. 실행 중 포커스 상실** — S8 RUNNING 중 Alt+Tab 또는 다른 창 클릭.
기대: **즉시 키 해제 + 커널 disarm + S8 → S9ErrorLocked**, 루프 종료, 안전 잠금 화면("No input is being sent. Unlock to return to setup."). FAIL: 캐릭터가 계속 이동하거나 방향키가 눌린 채 남음(정지 후 방향키를 직접 눌러 잔류 확인).

**N3. 실행 중 ESC** — S8 RUNNING 중 물리 ESC 1회.
기대: **S8 → S9ErrorLocked** (`PhysicalEscAbort`), 키 해제, disarm, 안전 잠금 화면. 참고: ESC는 게임 메뉴를 열 수도 있는데, 그건 앱 실패가 아니다 — 판정은 게임 화면이 아니라 Engine state가 S9인지로 한다. S7(일시정지)에서의 ESC는 전이가 없을 수 있으므로 반드시 S8에서 시험한다.

**N4. 일시정지 중 정지** — Caps Lock 일시정지(S7 PAUSED) 상태에서 트레이 복원 후 Advanced **Stop now**.
주의: 일시정지 중에는 첫 화면의 Turn hunt on/off 토글을 쓰지 않는다(S8이 아니므로 토글이 재시작 방향으로 동작할 수 있다). Stop now로 정지하면 **S6, Disarmed, 잠금 유지, prepared 해제**가 기대값이다. 이후 Caps Lock만 눌러서는 재시작되지 않아야 한다(Prepare→Start→Arm 재수행 필요).

**N5. 안전 잠금 후 Unlock** — N2/N3로 S9에 빠진 뒤 **Return to setup**(Unlock) 클릭.
기대: 드라이버가 유효하면 **S9 → S1IdleEditing**, 잠금 타깃·시퀀스·무장 전부 해제, Disarmed. 드라이버가 끊긴 상태면 S9에 머물며 `driver handle invalid` 류 오류가 표시되어야 한다(성공하면 FAIL). Unlock 후에는 타깃 잠금이 사라지므로 성공 지표(복구) 측정 시 H3부터 다시 잠근다.

**N6. 게이트 거부 (싼 음성 케이스, 입력 없이 확인 가능):**
- S5에서 Prepare runner → 거부 "Lock the target first (current state: S5SequenceSaved)".
- Prepare 없이 Start hunt → 거부 "Prepare the BT runner first: approve the built-in behavior, lock the target, then Prepare runner…".
- Advanced HWND 입력값이 잠긴 창과 다르면 → 거부 "does not match locked target".
- 드라이버 미연결 상태에서 준비 → "Fail-Closed: ArHidFilter driver not connected (SendInput fallback forbidden)" — SendInput 폴백이 전혀 없어야 한다.

## 4. Pass/Fail 판정 (S0–S9 전이 대조)

| 전이 | 경로 | PASS | FAIL |
|---|---|---|---|
| S0→S1 | 부팅 점검 통과 | Engine state S1, Driver 연결됨 | S1인데 입력 발생 / S9 사유 없음 |
| S0→S9 | 드라이버 실패·비관리자 | 사유(`DriverConnectFailed`/`NonAdminPrivilege`) 표시 | 원인을 알 수 없는 무반응 |
| S1→S4→S5 | 내장 동작 승인 | 무입력 dry-load 후 S5, 준비 전 임시값 없음 | 미승인 상태에서 잠금·시작 가능 |
| S5→S6 | 타깃 잠금 | HWND≠0 + exe 경로 잠금 | 빈 HWND 잠금 통과 |
| (S6 유지) | Prepare 게이트 | 조건 충족 시에만 prepared 설정, 실패 시 사유 배너 | HWND 불일치·미잠금인데 통과 |
| S6→S7 | Minimize & arm | 트레이 숨김 + armed=true | 숨김 실패 시 armed 상태로 남음 |
| S7→S8 | Caps Lock ON + 포커스 일치 | `S8 RUNNING`, 사이클 시작 | 클릭/다른 키로 시작, 포커스 불일치인데 시작 |
| S8→S7 | Caps Lock OFF (일시정지) | `S7 PAUSED`, 4방향 키 해제, 캐릭터 정지 | 키 잔류, S9로 떨어짐 |
| S7→S8 | Caps Lock ON 재개 | 포커스 일치 시에만 재개 | 다른 창 포커스인데 재개 |
| S8→S9 | ESC / 포커스 상실 / IOCTL·IME 차단 / 룬·모달(P0/P1) 가드 | 즉시 키 해제 + disarm + `S9 LOCKED` | 가드 상황에서도 계속 입력 |
| S8→S6 | Stop now (S7 경유) | 잠금 유지, Disarmed, prepared 해제 | Stop 후 Caps Lock만으로 재시작됨 |
| S7→S6 | Stop now / 트레이 복원 | Disarmed, 잠금 유지 | 복원했는데 armed 유지 |
| S9→S1 | Unlock (드라이버 유효) | 잠금·시퀀스·무장 해제, S1 | 드라이버 무효인데 Unlock 성공 |
| (변화 없음) | 무효 이벤트(N1 등) | 상태·무장 불변 | 잘못된 순서로 S8 도달 |

ROADMAP R2 추가 항목: **dwell ≥35ms** — UI 텔레메트리에 min-dwell 필드가 없으므로 `predicted_ms`(≈3000) 대비 `drift_ms`와 사이클 간격으로 간접 확인하고, 한계를 결과 문서에 명시한다. **스테이지 전환 오류 없음** = H2→H10 전 구간에서 Engine state가 기대 전이만 밟고 S9는 의도된 사유(N2·N3·가드)로만 진입.

## 5. 증거 기록표 (단계마다 채울 것)

스크린샷은 매 단계 **전체 앱 창**(Engine state·Driver·Input·Test mode + BT 배지·Caps Lock LED·Node·Cycle·Position·Guards·Loot sweep·Timers + 배너 원문)이 보이게 찍고, H8은 게임 화면 녹화/연속 캡처를 병행한다.

| 시각 | 단계 | Engine state | BT 배지 | Caps Lock LED | 배너/`bt-status` 원문 | Cycle·Node·XY | Guards(rune/modal·UIPI) | drift_ms | PASS/FAIL | 비고 |
|---|---|---|---|---|---|---|---|---|---|---|
| 예: 14:02:31 | H7 | S8RealtimeMotorLoop | S8 RUNNING | ON | (트레이) | 3 · lara_sweep_loot · (512, 480) | false/false · off | +12 | PASS | 캐릭터 좌측 이동 확인 |

§3 성공 지표 기록란: ① 설치→첫 S8 진입까지 걸린 시간(분:초), ② 첫 시도에서 재부팅·재시도 없이 H7 도달했는지, ③ N2/N3 → Unlock → 재잠금 → S8 재진입 성공 여부와 소요 시간(복구 성공률 산출용).

## 6. Abort / Rollback (예상 밖 동작 시 입력 중단 순서)

1. **물리 ESC** — 최우선. S8이면 S9 안전 잠금 + 키 해제 + disarm.
2. **Caps Lock OFF** — ESC가 닿지 않을 때. S8→S7 일시정지 + 방향키 해제.
3. **의도적 포커스 상실** (Alt+Tab) — 가드가 즉시 S9로 잠근다.
4. **트레이 복원 → Stop now** — Caps Lock 일시정지 후 복원하면 S7→S6가 되고, Stop now로 prepared까지 해제·disarm 확인.
5. **트레이 우클릭 Quit** — 최후 수단. 커널 disarm + pending IO 취소 후 종료되지만 방향키 KeyUp 해제는 명시되지 않으므로, 종료 후 각 방향키를 직접 눌러 잔류가 없는지 확인한다.
6. **작업관리자 강제 종료**는 최후의 수단으로만 사용하고, 종료 후 앱을 관리자 재실행해 Diagnostics가 Disarmed인지, `ar-drvctl status --strict`가 `ready:true`인지 확인한다.

키가 눌린 채 남는 증상이 있으면: Caps Lock 토글로 일시정지 해제를 한 번 더 시도 → 그래도 남으면 Quit/강제 종료 → 재실행 후 Disarmed 확인 → 필요 시 **재부팅**(필터 스택 초기화)이 안전한 롤백이다. 실행 중 UpperFilters 레지스트리를 수동 편집하거나 서비스를 삭제하지 않는다. 드라이버 자체를 걷어내려면 앱 제거(설치 프로그램이 UpperFilters 원복 + 드라이버 패키지 삭제)를 사용한다.

## 7. R2 완료 판정 요약

- H1–H10 전부 PASS + N1–N6 기대 상태 일치 + 키 잔류 0건이면 R2 통과로 기록한다.
- FAIL이 나오면 관찰값(상태·배너 원문·텔레메트리·drift)을 그대로 기록하고, 추측으로 성공 처리하지 않는다(ROADMAP 원칙: 실패 테스트를 약하게 만들지 않음).
- 룬/모달 가드(P1)로 S9에 들어가는 동작, dwell 직접 지표 부재 같은 관찰 한계는 FAIL이 아니라 "관찰값"으로 문서에 남겨 R1/R2 보완 릴리스 판단 재료로 쓴다.
