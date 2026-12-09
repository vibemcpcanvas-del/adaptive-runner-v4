# Product Design Research — Adaptive Runner v4

> 초안. 2026-12-10. 독자 전제: 프로덕션 개발 생명주기에 대한 이해가 일반 수준.
> 용어는 처음 등장할 때 풀어서 설명합니다. 이 문서는 발견이 쌓일 때마다 갱신됩니다.

## 1. 왜 이 문서가 필요한가

지금까지는 "내 PC에서 동작하는가"를 만들었습니다. 이제는 "남의 PC에서 팔릴 수 있는가"를
판단해야 합니다. 그 판단의 근거를 이 문서에 쌓습니다.

## 2. 소프트웨어 생명주기와 현재 위치

```text
기획 → 설계 → 개발 → 테스트 → 배포 → 운영·유지보수
                        ▲ 현재 위치 (개발 후기 ~ 파일럿 직전)
```

| 단계 | 이 제품에서의 의미 | 현재 상태 |
|---|---|---|
| 기획 | 누구의 어떤 문제를 풀 것인가 | 핵심 과업은 정해졌으나 문서에 명문화되지 않음 |
| 설계 | 화면·동작·안전 규칙 확정 | 상태 계약서는 확정, 소비자 흐름은 개선 중 |
| 개발 | 구현 | 코어·BT·설치 프로그램 완료 (v4.4.21) |
| 테스트 | 실제 환경 검증 | 설치·드라이버까지 확인, 라이브 사냥은 미검증(R2) |
| 배포 | 남의 PC에 설치되는 상태 | 테스터 모드 한계 (정식 서명 없음) |
| 운영 | 업데이트·장애 대응·지원 | 체계 없음 |

## 3. 초안에서 고정할 것 (견고성 기준)

1. **사용자 정의** — "메이플을 오래 켜두는 개인 사용자"로 한 문장 고정 (확정 초안)
2. **핵심 과업 하나** — 첫 화면에서 30초 안에 끝나는 일: 사냥 시작
3. **지원 범위** — Windows 10/11 64비트, 관리자 권한 실행 전제, Secure Boot ON PC는 정식 서명 전까지 범위 외
4. **배포 조건** — 정식 서명 전까지 "내부 테스트 전용" 명시. 테스터 모드의 한계(테스트서명 필요, 워터마크)를 사용자에게 솔직히 고지
5. **실패 시나리오** — 설치 실패/드라이버 차단/안전 잠금 시 사용자가 보는 문구와 복구법 일람
6. **성공 지표** — 설치 후 첫 사냥 시작 성공률, 첫 실행까지 걸리는 시간, 복구 성공률
7. **유지보수 약속** — 업데이트는 설치 프로그램 덮어쓰기, 문제는 GitHub 이슈로 수집

## 4. 리서치 트랙

| 트랙 | 주제 | 상태 |
|---|---|---|
| A | 배포·서명 요건 (Microsoft 공식 문서) | 완료 |
| B | 경쟁 제품 UX 패턴 (OBS, NVIDIA, 게이밍 도구) | 완료 (일부 확인 필요 표기) |
| C | 현재 UI 휴리스틱 감사 | 완료 |
| D | 안티치트 공존과 토글 UX 근거 | 완료 |

수집 원칙: 공식 문서 우선, 모든 주장에 출처 URL, 미확인 사항은 "확인 필요" 표기.
OBS 등은 코드 복제가 아닌 **패턴만 참조**합니다.

## 5. 발견 종합 (조사 완료 후 채웁니다)

- A. 배포·서명 요건 (Microsoft Learn 기준):
  - Windows 10 1607부터 Dev Portal 서명 없는 신규 커널 드라이버는 로드되지 않습니다. 자체 배포용 attestation과 Windows Update 배포용 WHQL은 요건이 다릅니다.
  - Attestation 제출에는 Partner Center 계정(Entra 전역 관리자, 무료 디렉터리 생성 가능), EV 코드서명 인증서 1개 이상, 회사 정보 등 등록이 필요합니다. 제출 처리는 보통 5영업일 이내입니다.
  - Attestation 서명은 "testing purposes only"로 제한됩니다. Windows Update 게시와 retail 보장은 WHQL(HLK 테스트 통과)이 별도로 필요합니다. attestation 서명 드라이버를 자체 인스톨러로 배포해 로드하는 것 자체가 허용되는지는 공식 문서로 확정되지 않아 **확인 필요**로 남깁니다.
  - Secure Boot가 켜져 있으면 테스트서명 켜기가 정책에 막힐 수 있고, HVCI/메모리 무결성은 새 Windows 11 장치에서 기본 켜짐입니다. 테스트서명 드라이버는 HVCI 호환 코드여야 합니다.
  - 결론: 현재 테스터 모드는 소비자 배포용이 아닙니다. 정식 배포의 전제조건은 EV 인증서 + Partner Center 계정 개설(R3)입니다.
- B. 경쟁 제품 패턴 (공식 문서 확인분만 기재, 미확인은 확인 필요):
  - OBS: 첫 실행 자동 구성 위저드(Tools에서 재실행 가능), Profile(설정 묶음)과 Scene/Source(대상)를 분리 보관, Window Capture는 드롭다운+제목 일치 우선순위, 시작/중지는 하단 Controls의 단일 주 버튼, Output은 Simple 기본·Advanced는 경고와 함께 분리, Help > Log Files로 로그 업로드 유도. → 우리에게: 첫 실행 위저드+재실행, 프로파일과 타깃 락 분리, 단일 ON/OFF 주 버튼, 기본/고급 분리, 로그 링크 복구 동선.
  - NVIDIA App: 실행 즉시 Home 직행, 로그인은 선택 기능만, 프로그램별 설정과 전역 설정 분리, Optimize 같은 주 행동 위에 프리셋 슬라이더+실시간 미리보기, 이전 드라이버 재설치/기본값 복원을 점 메뉴에 배치. → 첫 화면을 홈/타깃 목록으로, ON은 로그인 없이, 전역 기본값과 타깃별 설정을 구분.
  - Logitech G HUB: 홈 타일 클릭으로 기기 설정 진입, 상단 프로필 메뉴와 게임별 자동 프로필, 프리셋으로 시작, 전역 설정과 기기 설정 분리, 프로필은 AppData 저장+백업 안내. → 타깃 카드를 홈에, 프리셋 시작, 프로필 위치·백업 안내.
  - 확인 필요로 남긴 것: NVIDIA 설치 실패 상세 복구, G HUB 첫 실행 위저드 유무와 시작/중지 패턴 (해당 공식 페이지가 직접 조회에 차단됨).
- C. 현재 UI 문제 (휴리스틱 감사 요약):
  - [심각도 높음] 첫 화면은 DSL 편집기이고 BT 사냥은 하단 footer의 접힌 Advanced 안에 묻혀 있어 5초 내 사냥 경로 인식이 어렵습니다. → 첫 화면에 내장 사냥 카드 배치, 일반 시퀀스는 보조 경로로.
  - [높음] 승인·준비·저장·시작·정지 버튼이 모두 활성이라 잘못된 순서로 눌러도 원본 오류가 그대로 노출됩니다. → 단계별 비활성화 + 인라인 사유, 시작은 마지막 단계에서만 활성화.
  - [높음] 게이트 실패·잠금 해제 실패가 `transition guard failed: driver handle invalid` 같은 내부 문구로 표시되고 다음 행동이 없습니다. → 오류 코드를 문장으로 매핑하고 재시도/재부팅 안내를 붙입니다.
  - [높음] 드라이버 미연결이 상단 배지뿐이라 Create 진행은 막지 않습니다. → 첫 실행 체크리스트(재부팅→관리자 실행→테스트서명)로 승격합니다.
  - [중간] S0/S7 PAUSED, 텔레메트리 약어 등 내부 용어가 노출됩니다. → 소비자는 실행 중/일시정지/차단됨으로 번역하고 원본은 진단 정보로 숨깁니다.
  - [중간] 경로 입력·수동 HWND·DSL 문법 등 소비자가 매번 만질 설정이 아닌 요소가 기본 UI에 노출됩니다. → 프로파일 선택·대상·켜기/끄기만 노출하고 나머지는 Advanced로 격리합니다.
- D. 게임 공존 리스크: 로드된 입력 필터 자체가 자동 밴된다는 공식 근거는 없음. 확인되는 조치는 실행 차단·제한·킥이며 밴 기준은 게임사마다 다릅니다.
  - Vanguard는 TPM 2.0/Secure Boot/HVCI 등을 요구할 수 있고 VAN:RESTRICTION은 밴이 아닌 실행 차단입니다. 최신 Vanguard On-Demand는 게임 실행 중에만 드라이버를 켭니다. (support.riotgames.com, riotgames.com)
  - BattlEye FAQ는 밴을 실제 치트 목적 구성 요소로 한정하고, "Blocked loading of file"은 밴 위험이 없다고 명시합니다. 단 테스트 서명 모드는 지원하지 않아 종료를 요구합니다. (battleye.com/support/faq)
  - 결론: 토글 문구에 "밴 방지"를 보장하지 말고 "일부 안티치트는 커널 드라이버를 차단하거나 실행을 제한할 수 있습니다"로 적습니다. 테스트 모드 토글과 안티치트 설정은 별개임을 명시합니다.

## 6. 결정 표 (발견 → 결정)

| 우선순위 | 발견 | 결정 | 반영 위치 |
|---|---|---|---|
| P0 | 첫 화면이 DSL 편집기이고 BT 사냥이 footer에 묻힘 (C) | 첫 화면을 사냥 카드(프로파일/목표/전원)로, 시퀀스 편집은 보조 경로로 | R1.6 UI 재구성 |
| P0 | 게이트 실패가 내부 문구로 노출되고 다음 행동이 없음 (C) | 오류를 사용자 문장으로 매핑하고 재시도/재부팅 안내 버튼을 붙임 | R1 오류 처리 |
| P0 | 드라이버 미연결이 배지 수준이라 진행을 막지 않음 (C) | 첫 실행 체크리스트(재부팅→관리자 실행→테스트서명)로 승격 | R1 온보딩 |
| P0 | 토글 문구가 밴을 암시할 위험 (D) | "일부 안티치트는 차단/제한할 수 있음"으로 표기하고 테스트서명과 무관함을 명시 | R1 카피 |
| P1 | 모든 버튼 상시 활성화로 잘못된 순서 오류가 원본으로 노출 (C) | 단계별 비활성화+인라인 사유, 시작은 마지막 단계에서만 활성화 | R1.6 |
| P1 | 프로파일과 타깃이 한 덩어리 (B: OBS 분리 패턴) | 프로파일 선택과 타깃 락을 독립 요소로 분리 | R1.6 |
| P1 | 실패 시 로그·피드백 동선 부재 (B: OBS Help>Log, NVIDIA 피드백) | 오류 화면에 로그 복사/피드백 링크 배치 | R1 복구 |
| P2 | 정식 서명 없음 (A) | EV 인증서+Partner Center 개설 후 attestation/WHQL 판단 (retail 배포 허용 여부는 확인 필요) | R3 (보류) |
| P2 | 상시 로드 필터의 공존 부담 (D) | 필요 시 로드하는 On-Demand 모델 검토, WHCP/HVCI 호환성 유지 | R3 이후 |

## 7. 확정 결정 기록

- 정본은 클라우드 단독 배포판 (2026-12-09)
- 릴리스 자산은 설치 프로그램 1개
- 비밀정보 부재 시 테스터 모드 폴백, 릴리스 노트에 명시
- BT 패널은 프로파일/목표/전원만 노출하는 방향으로 단순화 (구현 대기)
- R3(정식 서명)는 구현 제외, 요건 리서치만 포함

## 8. 출처

- Microsoft Learn — Kernel-mode code signing policy: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/kernel-mode-code-signing-policy--windows-vista-and-later-
- Microsoft Learn — Code signing requirements / attestation / offerings / WHQL: https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/code-signing-reqs , https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/code-signing-attestation , https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/driver-signing-offerings , https://learn.microsoft.com/en-us/windows-hardware/drivers/install/whql-release-signature
- Microsoft Learn — Test-signing boot option: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/the-testsigning-boot-configuration-option
- Microsoft Learn — HVCI compatible code: https://learn.microsoft.com/en-us/windows-hardware/drivers/driversecurity/implement-hvci-compatible-code , https://learn.microsoft.com/en-us/windows/security/hardware-security/enable-virtualization-based-protection-of-code-integrity
- Microsoft — Windows Driver Policy: https://support.microsoft.com/en-us/windows/hardware/drivers/the-windows-driver-policy
- Riot — Vanguard security requirements / VAN:RESTRICTION / On-Demand: https://support.riotgames.com/en-us/riot/performance/vanguard-security-requirements , https://support.riotgames.com/en-us/riot/penalties/error-van-restriction , https://www.riotgames.com/en/news/vanguard-on-demand
- BattlEye FAQ: https://www.battleye.com/support/faq/
- OBS KB — Quick Start / Profiles / Overview / Window Capture / Help Portal: https://obsproject.com/kb/quick-start-guide , https://obsproject.com/kb/profiles , https://obsproject.com/kb/obs-studio-overview , https://obsproject.com/kb/window-capture-sources , https://obsproject.com/help/
- NVIDIA App 공식 런칭 투어: https://www.nvidia.com/en-us/geforce/news/nvidia-app-download-and-features/
- Logitech G HUB Basics 가이드: https://www.logitechg.com/en-us/software/guides/g-hub-basics
