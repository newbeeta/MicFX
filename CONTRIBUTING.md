# Contributing to MicFX

Start with [the build guide](BUILD.md). Keep changes focused and include steps to reproduce the problem, the Windows version and the devices involved. Use synthetic audio for tests.

- Run `cargo test --release --locked` before opening a pull request.
- After a UI change, run `node assets/gen.cjs` and include the updated HTML. Check both sidebar sizes and both tooltip languages.
- For audio changes, describe how you checked FX bypass, mute, recording and monitoring. State which tests used real hardware.
- Keep experimental driver work separate from app releases. Preserve the [driver license and credits](driver/COPYING.md).

Check [SECURITY.md](SECURITY.md) before reporting security problems.
