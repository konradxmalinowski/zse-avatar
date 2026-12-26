# ZSE Avatar

[Polski](README.md) | [Hear Konrad on the project page](https://konradxmalinowski.github.io/zse-avatar/en/)

Konrad is the virtual ambassador of a technical secondary school in Zduńska Wola, Poland. You ask by voice or by typing,
and he answers in Polish with a moving, photorealistic face. It is an ordinary Windows and Linux application. The whole
conversation happens on one computer: no paid services, no graphics card required, and no internet once the models are
downloaded.

![The conversation window](docs/img/rozmowa.jpg)

The interface, the knowledge and most of the documentation are in Polish. Issues and pull requests in English are welcome.

## Install

Get `ZSE-Avatar_…-setup.exe` (Windows 10 and 11), the `.deb` (Ubuntu 22.04+, Debian 12) or the `.AppImage` from
[releases](https://github.com/konradxmalinowski/zse-avatar/releases). If there is no version 2 there yet, build it from
source. The first start checks the computer and downloads the models that fit it, 0.7 to 7 GB. 4 GB of RAM is enough for the
prepared answers, 8 GB for the language model.

## How it answers

Parakeet recognises the speech. A question that matches one of over 180 prepared answers (the school, admission, exams, basics of technology) gets that answer, and the
voice starts after 0.2-0.9 s. Otherwise Qwen3.5 answers from passages of the school's documents. Every sentence is checked
before it is spoken: a number that is not in the sources or a name that is not on the public list does not pass. Piper makes
the voice and LivePortrait the face, at 25 frames a second.

Each engine is a separate process that talks to the application through pipes. See
[docs/ARCHITEKTURA.md](docs/ARCHITEKTURA.md), and [docs/POMIARY.md](docs/POMIARY.md) for measurements and for what has not
been tested yet.

## Build

You need Rust, Node 22, clang and CMake, plus the system libraries listed in [docs/BUDOWANIE.md](docs/BUDOWANIE.md).

```bash
git clone https://github.com/konradxmalinowski/zse-avatar
cd zse-avatar
node tools/build/package.mjs        # installers in target/release/bundle
cargo test --workspace
```

## Make your own

[docs/WLASNY_AWATAR.md](docs/WLASNY_AWATAR.md) lists everything to replace for another place: knowledge, name, greeting,
contact, logo and character. Another language needs more work: a Piper voice, pronunciation rules and safety filters.

## Licence

The code is under [MIT](LICENSE). [NOTICE.md](NOTICE.md) lists the exceptions: the compiled `zse-worker` is GPL-3.0, and the
school's texts and logo may not be used elsewhere. Konrad is a fictional character with a generated appearance.
