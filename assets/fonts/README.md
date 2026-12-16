# Bundled fonts

The fonts Chromavel ships (SPEC-TYP-001 section 6, [ADR-010](../../docs/architecture/technical-decisions.md#adr-010-text-stack)), and the notice for them. Every file is licensed under the SIL Open Font License, version 1.1; each license, with its copyright line, is in the `OFL-*.txt` file named below. The fonts are unmodified; only the files were renamed. The list of files and what each covers is also in code, in `crates/chromavel-text/src/bundled.rs`.

| File | Family | Version | Source | License |
| --- | --- | --- | --- | --- |
| `Inter-Variable.ttf` | Inter | 4.001 | [google/fonts `ofl/inter`](https://github.com/google/fonts/tree/main/ofl/inter) (`Inter[opsz,wght].ttf`) | [OFL-inter.txt](OFL-inter.txt) |
| `Inter-Italic-Variable.ttf` | Inter | 4.001 | the same (`Inter-Italic[opsz,wght].ttf`) | [OFL-inter.txt](OFL-inter.txt) |
| `SourceSerif4-Variable.ttf` | Source Serif 4 | 4.004 | [google/fonts `ofl/sourceserif4`](https://github.com/google/fonts/tree/main/ofl/sourceserif4) (`SourceSerif4[opsz,wght].ttf`) | [OFL-sourceserif4.txt](OFL-sourceserif4.txt) |
| `JetBrainsMono-Variable.ttf` | JetBrains Mono | 2.211 | [google/fonts `ofl/jetbrainsmono`](https://github.com/google/fonts/tree/main/ofl/jetbrainsmono) (`JetBrainsMono[wght].ttf`) | [OFL-jetbrainsmono.txt](OFL-jetbrainsmono.txt) |
| `NotoSansArabic-Variable.ttf` | Noto Sans Arabic | 2.012 | [google/fonts `ofl/notosansarabic`](https://github.com/google/fonts/tree/main/ofl/notosansarabic) (`NotoSansArabic[wdth,wght].ttf`) | [OFL-notosansarabic.txt](OFL-notosansarabic.txt) |
| `NotoSansHebrew-Variable.ttf` | Noto Sans Hebrew | 3.001 | [google/fonts `ofl/notosanshebrew`](https://github.com/google/fonts/tree/main/ofl/notosanshebrew) (`NotoSansHebrew[wdth,wght].ttf`) | [OFL-notosanshebrew.txt](OFL-notosanshebrew.txt) |
| `NotoSansDevanagari-Variable.ttf` | Noto Sans Devanagari | 2.007 | [google/fonts `ofl/notosansdevanagari`](https://github.com/google/fonts/tree/main/ofl/notosansdevanagari) (`NotoSansDevanagari[wdth,wght].ttf`) | [OFL-notosansdevanagari.txt](OFL-notosansdevanagari.txt) |
| `NotoSansSC-Regular.otf` | Noto Sans SC | 2.004 | [notofonts/noto-cjk `Sans/SubsetOTF/SC`](https://github.com/notofonts/noto-cjk/tree/main/Sans/SubsetOTF/SC) | [OFL-notosanssc.txt](OFL-notosanssc.txt) |
| `NotoEmoji-Variable.ttf` | Noto Emoji (monochrome) | 3.002 | [google/fonts `ofl/notoemoji`](https://github.com/google/fonts/tree/main/ofl/notoemoji) (`NotoEmoji[wght].ttf`) | [OFL-notoemoji.txt](OFL-notoemoji.txt) |

Retrieved 2026-12-16. The first four files are the initial set, 1,282 KB with Brotli (SPEC-TYP-001 TR-5); the Noto files are fallbacks that the engine asks for when text needs them.
