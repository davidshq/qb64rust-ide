# Decisions

One dated row per decision about the IDE, oldest first. A row marked "user" is the user's ruling, in their
words. Decisions about the compiler, the language server and the debug adapter are in QB64Rust's
`docs\DECISIONS.md`.

| Date | Decision | Details |
|---|---|---|
| 2026-12-20 | **A prototype of an IDE on gpui is built in a repo of its own** (user: "build the gpui prototype in a new repo in qb64new, not as part of this repo") | QB64Rust's `studies\archive\72` §9; the OpenSpec change `prototype-window` |
| 2026-12-21 | **The project has an IDE of its own beside the VS Code extension** (user: "Yes"), **built on gpui** with the code editor of `gpui-component` (user: "gpui"). The extension stays | QB64Rust's `studies\archive\72` §10 |
| 2026-12-21 | **The IDE stays in this repo, apart from QB64Rust** (user: "we will not move the ide into the main repo"), **and Windows comes first** (user: "Windows is first") | QB64Rust's `studies\archive\72` §10 |
| 2026-12-21 | **The IDE is for anyone who wants it, and does not send people to VS Code** (user: "I don't think we want to move people to VS Code? The editor should be an experience for anyone who wants it."). **It is a full-featured IDE** (user: "We want a full-featured IDE, not some crippled beginner toy."). *Instead of* the first draft of study 01, which put the beginner first and listed features to leave out | `studies\01-the-ide.md` §2, §3 and §6 |
| 2026-12-21 | **The default keys are today's common ones, not QB64pe's** (user: "default keys should be today's common ones"). QB64pe's keys are a key set to choose. *Instead of* QB64pe's F8, F7 and F6 for stepping as the default | `studies\01-the-ide.md` §5a item 1 |
| 2026-12-21 | **F5 runs the program with the debugger, and Ctrl+F5 without** (user: "yes, F5 with debugger, Ctrl+F5 without"), as Visual Studio does. *Instead of* QB64pe's way, where F5 runs with no debugger and another key starts a debug run | `studies\01-the-ide.md` §5a item 2 |
| 2026-12-21 | **Six features from the survey of 62 IDEs join the feature list** (user: "add the panel's picks to the IDE study"): closing never asks to save and unsaved changes come back; a local history without Git; expanding the selection to the enclosing block; a scratch program; where each word comes from; all in step 1. A health check of the toolchain, in step 2. The survey's other ideas go into the "Later" rows | `studies\01-the-ide.md` §6 and §6a; `..\basic-renaissance\25-ide-survey\README.md` |
