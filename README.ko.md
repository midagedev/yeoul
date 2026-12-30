# 여울 · yeoul: 앱에 넣는 터미널

[![ci](https://github.com/midagedev/yeoul/actions/workflows/ci.yml/badge.svg)](https://github.com/midagedev/yeoul/actions/workflows/ci.yml)
[![rattle](https://github.com/midagedev/yeoul/actions/workflows/rattle.yml/badge.svg)](https://github.com/midagedev/yeoul/actions/workflows/rattle.yml)
[![MIT](https://img.shields.io/badge/license-MIT-2b7a78)](LICENSE)

[**브라우저에서 써 보기**](https://yeoul.midagedev.com/ko.html) · [웹 터미널에서 한글이 깨지는 이유](https://yeoul.midagedev.com/hangul.html) · [비교](#비교) · [English](README.md)

[![사이트의 터미널에 글자로 그린 블랙홀, 협곡의 급류, 다섯 봉우리. 마우스로 돌립니다](https://raw.githubusercontent.com/midagedev/yeoul/media/site.webp)](https://yeoul.midagedev.com/)

웹 페이지, Electron, Tauri 앱과 Swift, Flutter, Kotlin, Go 앱에 터미널을 넣습니다. Rust 엔진 하나에 플랫폼마다 화면이 있습니다.
안내(영문): [Tauri](https://yeoul.midagedev.com/tauri-terminal.html) · [Electron](https://yeoul.midagedev.com/electron-terminal.html) ·
[SwiftUI](https://yeoul.midagedev.com/swiftui-terminal.html) · [xterm.js와 비교](https://yeoul.midagedev.com/xterm-alternative.html)

엔진은 프로그램이 출력한 바이트를 받아 화면으로 만듭니다. 입출력도, 의존성도, `unsafe`도 없습니다. 같은
소스가 안정판 `rustc`와 [Rattle](https://github.com/anthropics/rattle) 양쪽에서 컴파일됩니다.

여울은 강이나 개울에서 물살이 빠르게 흐르는 얕은 곳입니다. 위 그림은 [사이트](https://yeoul.midagedev.com/ko.html)의 첫 화면입니다. 글자만
찍힌 터미널입니다.

```rust
let mut term = yeoul::Term::new(80, 24, 1000);
term.feed("안녕하세요".as_bytes());
assert_eq!(term.row(0).unwrap().text(), "안녕하세요");
```

```toml
[dependencies]
yeoul = "0.1"
```

아직 0.1이고, 인터페이스는 바뀔 수 있습니다.

| 쓰는 곳 | |
|---|---|
| Electron, Tauri, Wails, 웹 페이지, React, Svelte | [`npm install yeoul`](web/package/README.md) |
| Swift로 만드는 macOS, iOS 앱 (SwiftUI, AppKit, UIKit 화면 포함) | [`swift/`](swift/README.md), Swift 패키지 |
| Flutter (데스크톱, 모바일) | [`flutter pub add yeoul`](flutter/README.md) |
| Android (Kotlin 화면) | [`io.github.midagedev:yeoul-android`](android/README.md) |
| Go (Fyne, Gio 위젯) | `go get github.com/midagedev/yeoul/go/fyne` 또는 `.../go/gio`, [안내](go/README.md) |
| C, 그리고 C를 부를 수 있는 모든 언어 | [`native/`](native/README.md) |

같은 바이트를 플랫폼마다 [자기 방식으로 그린 화면](docs/scene/README.md)입니다.

<table>
<tr><td width="50%"><a href="web/package/README.md"><img src="https://raw.githubusercontent.com/midagedev/yeoul/media/web.webp" alt="Web, Electron, Tauri"></a><br><b>Web, Electron, Tauri</b></td>
<td width="50%"><a href="swift/README.md"><img src="https://raw.githubusercontent.com/midagedev/yeoul/media/swift.webp" alt="Swift"></a><br><b>Swift</b></td></tr>
<tr><td width="50%"><a href="flutter/README.md"><img src="https://raw.githubusercontent.com/midagedev/yeoul/media/flutter.webp" alt="Flutter"></a><br><b>Flutter</b></td>
<td width="50%"><a href="android/README.md"><img src="https://raw.githubusercontent.com/midagedev/yeoul/media/android.webp" alt="Android"></a><br><b>Android</b></td></tr>
<tr><td width="50%"><a href="go/README.md"><img src="https://raw.githubusercontent.com/midagedev/yeoul/media/go.webp" alt="Go"></a><br><b>Go</b></td><td></td></tr>
</table>

[![같은 한글 입력을 xterm.js는 ㅇㄴㅎ세요로, 여울은 안녕하세요로 받습니다](https://raw.githubusercontent.com/midagedev/yeoul/media/korean.webp)](https://yeoul.midagedev.com/hangul.html)

Safari를 비롯한 애플 웹뷰가 한글을 보내는 방식을 양쪽에 똑같이 재생한 것입니다. [글자가 사라지는 이유와 해결 방법](https://yeoul.midagedev.com/hangul.html)

[![Go 화면에서 도는 Bubble Tea 프로그램: 마우스로 끄는 창, 불꽃, 그러데이션](https://raw.githubusercontent.com/midagedev/yeoul/media/charm.webp)](go/README.md#with-charm)

Bubble Tea 2.4.1의 예제 67개는 모두 Charm의 에뮬레이터와 칸 하나까지 같은 화면이 됩니다. [Go에서 쓰기와 확인한 내용](go/README.md#with-charm).

## 비교

alacritty_terminal 0.26.0, libghostty-vt 1.1.0과 비교했습니다. 속도는 초당 MiB입니다.

| | 여울 | alacritty | Ghostty |
|---|--:|--:|--:|
| 정확성 (438개 중) | 435 | 320 | 420 |
| 한글 | **635** | 137 | 376 |
| 컴파일러 출력 | **902** | 173 | 333 |
| 영문 | **1685** | 164 | 1117 |
| 중국어·일본어 | 951 | 189 | **1041** |
| 짧은 영문 줄이 계속 올라갈 때 | **244** | 99 | 97 |
| 일반 글 1만 줄의 메모리 (MiB) | **0.8** | 28.2 | 9.8, 압축하면 1.4 |

속도는 2026년 12월 24일에 GitHub 러너(AMD EPYC 9V45)에서 쟀습니다. 네 번 잰 것 가운데 여울에 가장 불리했던 결과입니다.
입력은 저희가 만들었고, 이 입력들을 보면서 여울을 빠르게 고쳤습니다. 전체 표와 측정 조건은
[영어 README](README.md#how-it-compares)에 있고, [`versus/`](versus)로 직접 재 볼 수 있습니다.

시험 438개는 저희가 표준 문서를 보고 만들었습니다. 여울은 처음에 370개를 통과했고, 틀린 것을 보면서 고쳐 438개를
모두 통과했습니다. 다른 둘은 그런 과정을 거치지 않았습니다. 그 뒤 3개는 일부러 포기했습니다. 표준대로 하면 꽉 찬 줄을
지울 때 마지막 글자가 사라져서 xterm.js처럼 남깁니다.

## 브라우저

[데모](https://yeoul.midagedev.com/)에서 바로 써 볼 수 있습니다. `web/`에 WebAssembly 모듈과 화면이 있고,
[gadak](https://github.com/midagedev/gadak)의 터미널이 이 화면을 씁니다. npm에는
[`yeoul`](https://www.npmjs.com/package/yeoul)로 있고(`npm install yeoul`), [Electron](examples/electron)과 [Tauri](examples/tauri) 예제도 있습니다. macOS 웹뷰에서 두벌식으로 친 한글이 제대로
들어가는 것을 확인했습니다. Linux에서는 ibus-hangul로 Chromium과 WebKit에서 확인했습니다. 다만 Linux의 WebKit에서는
조합 중에 화면을 클릭하면 그 글자가 두 번 들어갑니다. 일반 입력 칸에서도 똑같이 생기는 일입니다. iOS 26.2와 18.6의
한글 자판은 시뮬레이터의 Safari에서(`web/tools/ios`), Android의 Gboard 한글 자판은 에뮬레이터에서 눌러 봤고, 실제 휴대폰과 Windows의 입력기, Firefox에서는 아직 써 보지 않았습니다.
플랫폼마다 무엇을 어떻게 확인했는지는 [점검 기록](https://yeoul.midagedev.com/hangul-ios.html)에 있습니다.

## 한글

- 한글은 두 칸을 차지하고, 첫가끝 자모도 한 글자로 묶습니다(mode 2027을 켰을 때).
- 유니코드 18.0.0의 글자 너비와 글자 묶음 규칙을 따릅니다.

기능, 시험 방법, Rattle과 WebAssembly 빌드는 [영어 README](README.md)와 [docs/rattle.md](docs/rattle.md)에 있습니다. 어떤 부분을 어떤 가정 아래 증명했는지는
[docs/proofs.md](docs/proofs.md)에 있습니다.

[MIT 라이선스](LICENSE)입니다. 유니코드 데이터에서 만든 표는 [유니코드 라이선스](LICENSE-UNICODE)를 따릅니다.

## 기여

버그 제보와 수정을 환영합니다. 코딩 에이전트로 만든 기여도 환영합니다. 자세한 것은 [`CONTRIBUTING.md`](CONTRIBUTING.md)에 있습니다.
