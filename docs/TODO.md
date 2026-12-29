# To do

Items for the IDE that are wanted but not yet placed in a step of `studies\01-the-ide.md` §8. A done item is
removed; its record is the commit.

- **A welcome page** (user, 2026-12-21: "I kind of like a welcome page, though that could come later"). It
  goes against rule 3 of `studies\01-the-ide.md` §4 as written: "no welcome page, no question before the
  first run". The rule is to be reworded when this is designed.
- **Modes** (user, 2026-12-21), such as a beginner mode or levels. They go against rule 2 of
  `studies\01-the-ide.md` §4 as written: "no modes". To be weighed later.
- **Report the ✕-as-emoji bug to gpui** (user, 2026-12-21). In `gpui_renderer_wgpu` 0.3.0, the text system
  given Windows' fonts takes ✕ (U+2715) as an emoji from Segoe UI Emoji, draws it as a one-byte mask, and
  hands that to a four-byte color texture. wgpu then rejects the upload ("Copy at offset 0 for 1368 bytes
  would end up overrunning the bounds of the Source buffer of size 342"). `src/screenshot_tests.rs` works
  around it by loading only its own fonts. Draft the issue for the user to read before anything is posted.
- **After Save As, the debugger can stop at a breakpoint that the window no longer shows** (2026-12-28, found by
  reading the code, not yet seen in a run). `write_as` in `src/saving.rs` gives the breakpoints to the new name, but does
  not call `breakpoints_changed` for the old one. So a program that runs meanwhile keeps the old file's breakpoints. To be
  fixed in a commit of its own, with a test that saves a program under a new name while it runs.
- **A terminal panel** (user, 2026-12-21: "leave it out for now, add to todo"): a command prompt inside the
  IDE. Left out until someone asks for it. It needs a place in the layout of `studies\01-the-ide.md` §5,
  since the bottom panel holds only lists that point into the code (rule 7).
