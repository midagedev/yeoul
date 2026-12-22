# 여울 · yeoul

터미널 엔진입니다. 프로그램이 출력한 바이트를 넣으면 화면이 나옵니다. 입출력도, 의존성도, `unsafe`도 없습니다. 같은
소스가 안정판 `rustc`와 [Rattle](https://github.com/anthropics/rattle) 양쪽에서 컴파일됩니다.

여울은 강이나 개울에서 물살이 빠르게 흐르는 얕은 곳입니다. [English](README.md)

```rust
let mut term = yeoul::Term::new(80, 24, 1000);
term.feed("안녕하세요".as_bytes());
assert_eq!(term.row(0).unwrap().text(), "안녕하세요");
```

```toml
[dependencies]
yeoul = { git = "https://github.com/midagedev/yeoul" }
```

아직 0.1이고 crates.io에는 없습니다. 인터페이스는 바뀔 수 있습니다.

## 비교

2026년 12월 22일에 alacritty_terminal, libghostty-vt와 함께 쟀습니다.

| | 여울 | alacritty | Ghostty |
|---|--:|--:|--:|
| 정확성 (438개 중) | 438 | 320 | 420 |
| 한글 처리 속도 (MiB/s) | 172 | 169 | **354** |
| 컴파일러 출력 처리 속도 (MiB/s) | 226 | 185 | **413** |
| 일반 글 1만 줄의 메모리 (MiB) | 1.5 | 28.2 | 9.8, 압축하면 1.7 |

시험 438개는 저희가 표준 문서를 보고 만들었습니다. 여울은 처음에 370개를 통과했고, 틀린 것을 보면서 고쳐 438개가
됐습니다. 다른 둘은 그런 과정을 거치지 않았습니다. 속도는 아홉 가지 입력 모두에서 Ghostty가 더 빠르고, 스크롤은
alacritty보다도 느립니다. 색이 많은 출력도 그렇습니다. 이 수치는 `rustc`로 빌드해 쟀습니다. 전체 표는 [영어 README](README.md#how-it-compares)에
있습니다.

## 한글

- 한글은 두 칸을 차지하고, 첫가끝 자모도 한 글자로 묶습니다(mode 2027을 켰을 때).
- 유니코드 18.0.0의 글자 너비와 글자 묶음 규칙을 따릅니다.

기능, 시험 방법, Rattle과 WebAssembly 빌드는 [영어 README](README.md)와 [docs/rattle.md](docs/rattle.md)에 있습니다.

[MIT 라이선스](LICENSE)입니다. 유니코드 데이터에서 만든 표는 [유니코드 라이선스](LICENSE-UNICODE)를 따릅니다.
