# nasus-find

<p align="center">
  <a href="../../README.md">简体中文</a> |
  <a href="README.en.md">English</a> |
  <a href="README.ja.md">日本語</a> |
  <strong>한국어</strong> |
  <a href="README.es.md">Español</a> |
  <a href="README.de.md">Deutsch</a> |
  <a href="README.ru.md">Русский</a> |
  <a href="README.fr.md">Français</a> |
  <a href="README.hi.md">हिन्दी</a>
</p>

Windows 개발자와 AI 헤비 유저를 위한 오픈소스 초고속 로컬 검색 워크벤치(Rust + Tauri v2)입니다. Windows 기본 검색보다 빠르고, 기존 파일 검색 도구보다 개발 및 AI 워크플로우를 깊이 이해하는 통합 로컬 진입점을 지향합니다.

> 현재 상태: MVP 2 및 커맨드 덱 UI 개편 완료 -- 32 B 컴팩트 메모리 인덱스, 독립 읽기 전용 NTFS MFT / USN 서비스, `tantivy 0.27` + 무사전 CJK Bigram 전문 검색에 더해 단일 통합 검색 바, 8종 풀서피스 라이트/다크 컬러 테마, 4종 앰비언트 동적 배경, 테마 연동 벡터 로고·트레이 아이콘 및 중/영 다국어 UI를 지원합니다.

## 화면 미리보기

**웜 크림(라이트) -- 전문 검색 및 AI 대화 흐름 즉시 미리보기**

![웜 크림 라이트 -- 전문 검색 및 AI 대화 미리보기](../images/showcase-light.png)

**트와일라잇 코발트(다크 + 반딧불이) -- 지식 베이스 전문 하이라이트 및 Markdown 미리보기**

![트와일라잇 코발트 다크 -- 지식 베이스 전문 하이라이트 및 Markdown 미리보기](../images/showcase-dark.png)

**노르딕 파인(설정) -- 8종 컬러 테마, 4종 동적 배경, 언어 및 인덱싱 모드 관리**

![노르딕 파인 설정 -- 외관 테마, 동적 배경 및 인덱스 모드 관리](../images/showcase-settings.png)

## 핵심 기능

- **컴팩트 병렬 인덱스 엔진**: 32 B `CompactNode` + 연속 UTF-8 `StringArena` + 희소 `PinyinPool` + 4 B 문자 비트마스크 L2 사전 필터링 + 멀티스레드 샤딩 Top-K 검색. 102만 합성 노드 기준 상주 메모리 **60.90 MB**, 일반 키 입력 응답 **1.92--13.31 ms** 실측.
- **이중 모드 초고속 검색(워크스페이스 / 전체 디스크 NTFS)**: 메인 데스크톱 앱은 항상 UAC 권한 상승 없이 실행되며 `.gitignore` 인식 워크스페이스 스캔과 실시간 감시를 기본 제공합니다. 필요 시 311 KB 독립 서비스 `nasus-find-ntfs.exe`를 1회 UAC 승인으로 설치하면 SDDL 보호 바이너리 Named Pipe를 통해 전체 디스크 NTFS 초고속 검색과 200 ms USN 증분 동기화를 활성화할 수 있습니다.
- **중국어 병음 및 카멜케이스 친화적**: 병음(전체 / 초성), 카멜케이스 약어, Windows 복합 검색 문법, `.gitignore` 및 노이즈 디렉터리 자동 감점, Frecency 방문 빈도 영속화를 기본 지원합니다.
- **로컬 AI 대화 읽기 전용 검색 및 전문 검색(MVP 2)**: Antigravity / Gemini, Codex, Claude Code 로컬 세션을 엄격히 읽기 전용으로 파싱합니다. 내장 `tantivy 0.27` + 무사전 CJK Bigram/Unigram 엔진으로 `fts:` / `fts:ai:` / `fts:doc:` 또는 상단 전문 탭에서 장문 AI 대화 전체 본문과 지정 지식 폴더(Markdown / 노트 / 코드)를 검색하고, 하이라이트 스니펫 및 일치 턴 자동 위치 이동을 제공합니다. 15 MB `IndexWriter`는 커밋 즉시 해제되며 지문(fingerprint) 기반 증분 동기화를 수행하고 전체 디스크 본문은 스캔하지 않습니다.
- **리치 미디어 즉시 미리보기 및 쾌적한 인터랙션**: 코드 구문 강조, Markdown 렌더링 / 소스 전환, 4 MB 이하 이미지 인라인 미리보기(샌드박스 SVG 포함), 정렬된 폴더 드릴다운(클릭 탐색 / 더블클릭 실행), 제거 가능한 필터 칩, 검색 기록 탐색, 폭이 저장되는 드래그 분할 패널.
- **8종 풀서피스 컬러 테마, 동적 배경 및 중/영 UI**: 시스템 / 라이트 / 다크 모드와 8종 풀서피스 컬러 테마, 테마 연동 레이더 펄스 벡터 로고, 간체 중국어 / English 실시간 전환, 그리고 「뇌우(유리창 빗방울 포함) / 첫눈(적설 지면 포함) / 유성우 / 반딧불이(구분선 링 버스트 포함)」 4종 앰비언트 배경을 제공합니다(기본 꺼짐 시 0 KB, 창 숨김 시 자동 정지).
- **완성도 높은 Windows 데스크톱 경험**: 단일 인스턴스 보호 및 재실행 시 창 깨우기, 포커스 해제 시 자동 숨김(네이티브 대화상자 오동작 방지 가드 포함), 실제 IDE 자동 감지(Cursor / VS Code / IntelliJ IDEA, 콘솔 깜빡임 없음), 전역 단축키 사용자 지정, UAC 없는 시작 프로그램 등록.

## 설치 및 소스 빌드

**직접 설치(권장)**: [GitHub Releases](https://github.com/turoDog/nasus-find/releases)에서 최신 설치 파일을 다운로드하세요:

- `nasus-find_0.2.0_x64-setup.exe`(NSIS 설치 프로그램, UAC 없는 워크스페이스 모드로 즉시 실행)
- `nasus-find_0.2.0_x64_en-US.msi`(표준 Windows Installer MSI 패키지)
- 전체 디스크 NTFS 초고속 검색을 사용하려면 선택형 독립 서비스 `nasus-find-ntfs.exe`를 같은 폴더에 두고 설정 화면에서 「전체 디스크 서비스 설치」를 클릭하세요.

**소스 개발 및 빌드**: Windows 10/11, Rust(`rustc` / `cargo`), Visual Studio C++ Build Tools, Node.js(v26+ 검증), WebView2 Runtime(Windows 11 기본 내장)이 필요합니다.

핫 리로드 개발 모드 실행(Vite 프런트엔드 + Tauri 창 자동 실행):

```powershell
npm.cmd install
npm.cmd run tauri dev
```

독립 릴리스 바이너리(프런트엔드 내장, 순수 GUI) 및 선택형 NTFS 서비스 빌드:

```powershell
npm.cmd run build
cargo build -p nasus-find --release --features custom-protocol -j 1
cargo build -p nasus-find-ntfs --release -j 1
```

빌드 산출물은 `target\release\nasus-find.exe` 및 `target\release\nasus-find-ntfs.exe`에 생성됩니다.

Windows 설치 프로그램(NSIS / MSI) 빌드:

```powershell
npm.cmd run tauri build
```

## 검색 문법(메모리 증가 없는 실시간 필터링)

- **전문 본문 검색**: `fts:분산락`(AI 장문 대화 + 지식 문서 본문 검색 및 하이라이트 스니펫), `fts:ai: Redisson`(AI 대화만), `fts:doc: ext:md 아키텍처`(지식 문서만), `fts:아키텍처 !폐기`(제외어)
- **불리언 및 제외**: 공백 AND(`"공백 포함 구문"` 지원), `|` OR(`makefile | *.rs`), `!` NOT(`readme !node_modules`)
- **와일드카드 및 정규식**: `*.rs`, `User*Service.java`, `regex:^IMG_\d+`
- **확장자 및 카테고리**: `ext:rs;ts;tsx`, `noext:`, `kind:code|doc|image|video|audio|archive|config`, `file:` / `folder:` / `p:` / `ai:`
- **크기 및 수정일**: `size:>10mb`, `size:1mb..5mb`, `size:empty`, `dm:today`, `dm:7d`, `dm:2026-12-01..2026-12-30`
- **Windows 경로 범위 및 스마트 붙여넣기**: `D:\projects\ matcher`, `in:nasus`, `~/Desktop/`; `file:///...`, 따옴표 경로, `:줄:열` 붙여넣기 자동 정리

## 주요 단축키

- `Alt + Space`(설정에서 프리셋 변경 가능, 충돌 시 자동 폴백): 중앙 플로팅 검색창 전역 호출 / 숨기기
- `Ctrl + /` 또는 `F1`: 앱 내 검색 문법 및 단축키 치트시트 열기 / 닫기(예시 클릭으로 바로 입력)
- `Ctrl + ,`: 설정 패널 열기 / 닫기, `F5` / `Ctrl + R`: 백그라운드 인덱스 재스캔
- `↑` / `↓` 또는 `Ctrl + N` / `Ctrl + P`: 결과 이동, `PageUp` / `PageDown`: 페이지 이동, `Ctrl + Tab`: 범위 탭 순환
- `Alt + 1` ~ `Alt + 9`: 1--9번 항목 즉시 열기, `Alt + ↑ / ↓`: 최근 검색 기록 탐색, `Alt + P`: 미리보기 토글, `Ctrl + L`: 검색창 포커스 및 전체 선택
- `Enter`: 기본 프로그램으로 열기, `Ctrl + Enter` / `Ctrl + O`: 탐색기에서 위치 열기, `Ctrl + E`: 기본 IDE로 열기, `Ctrl + T`: 터미널 열기
- `Ctrl + C`: 전체 경로 또는 AI 대화 복사, `Ctrl + Shift + C`: 파일명만 복사, `Esc`: 단계별 복귀 또는 창 숨기기

## 관련 문서

- [프로젝트 로드맵 및 검증 현황](../../ROADMAP.md)
- [시스템 아키텍처 설계](../architecture.md)

## 라이선스

본 프로젝트는 [MIT License](../../LICENSE) 하에 오픈소스로 공개되어 있습니다.
