# 02. Extensions: how the IDE could take plugins, and whether it can use other editors'

**Status:** a draft, open until the user answers §9. Written by Claude on 2026-12-21, at the user's request:
"write a study of how extensions should be done. I'm particularly interested if we can support other systems
plugins without a lot of hassle. e.g., if we wrap them somehow … Why did Zed not use VSC extensions? … I'm
particularly interested in being able to utilize VSC extensions."

The recommendations and the judgments are Claude's, and the panel is role-played by Claude. Nothing here is
decided. This is the study that the IDE study's "Later, each with a study first" row asks for before
"Add-ins" (`01-the-ide.md` §6).

**What it rests on.** Web searches on 2026-12-21 and one page fetch (RSCode's README and its page on
openapps.pro). Each fact names its source in §10. Most were read through a search engine's extracts, not the
whole page. Facts that could not be checked are marked so, and §11 lists them. No extension host was built or
run.

## 1. Short answer

- **Zed did not run VS Code extensions because of how it was built, not because of a lack of interest.** A
  VS Code extension is JavaScript written against VS Code's own API, which is large and shaped by VS Code's
  window. To run one, an editor needs a JavaScript runtime, the API rebuilt or bridged, and for many
  extensions a web engine. Zed's founder had seen extensions slow Atom down. He chose sandboxed WebAssembly
  on a background thread instead. Microsoft's marketplace is also closed to editors that are not Microsoft's
  (§2).
- **The part of a VS Code extension worth the most already works everywhere.** Many language extensions are
  a thin client around a language server or a debug adapter. LSP and DAP servers run in any editor that
  speaks the protocols, and the IDE already does (§3).
- **"Wrapping" works in layers, and the cost rises steeply from one layer to the next** (§4):
  1. Reading the declarative files inside a `.vsix` (themes, snippets, bracket and comment rules, debugger
     declarations) needs no JavaScript. It is small, safe work.
  2. TextMate grammars need a second highlighting engine beside Tree-sitter. That is medium work, with
     known gaps.
  3. Running the extensions' code means shipping VS Code's own extension host on Node or Bun, and writing
     the window's half of its private protocol in Rust. This has now been done on gpui: RSCode runs
     extensions "unchanged in VS Code's extension host on Bun". But it is a port of VS Code's whole
     workbench, and it keeps up with VS Code's monthly releases.
- **Other editors' plugins are a worse fit than VS Code's**, with one exception. Zed's grammar extensions are
  Tree-sitter grammars and query files. Those are what the IDE's editor (`gpui-kit`) already uses (§5).
- **Recommended (§7):**
  - Build no plugin system until there are features to plug in (the IDE study's rule 9).
  - When plugins come, start with layer 1: VS Code themes, snippets and language settings from a `.vsix` or
    from Open VSX.
  - The IDE's own plugins should be WebAssembly components, as Zed's and Lapce's are.
  - A bridge to real VS Code extensions should come only as an optional download, after a prototype has
    measured its cost. The study names what that prototype must show.

## 2. Why Zed did not use VS Code extensions

The user asked this directly. Zed has not published one statement of its reasons (none was found). The
reasons below are pieced together from what Zed's founder said, from Zed's documentation, and from the
marketplace's terms. Which reasons weighed most is Claude's reading.

| Reason | Evidence |
|---|---|
| **Extensions must not slow the editor.** Zed sells speed first | Nathan Sobo, Zed's founder, on Atom, which he also led: inviting extensions into the main thread was "a nightmare". Zed runs extensions as WebAssembly modules in Wasmtime, on a background thread (Changelog interview, through a search extract) |
| **The VS Code API is VS Code's window.** Its calls name VS Code's tree views, webviews, terminals, status bar and source control panel. A host must rebuild each one, or the extensions that use it break | Theia rebuilt it, as a foundation project. Its daily report checks the API "only … on an interface level" and not the behavior behind it. In 2023 the Eclipse Foundation still claimed "full compatibility" (Theia's docs) |
| **It needs a JavaScript runtime and, for many extensions, a web engine.** VS Code runs its extensions in a separate Node process. Webviews are HTML pages | Commentary on Zed against VS Code names this cost in memory, start time and input delay (secondary source) |
| **The marketplace is closed to other editors.** The Visual Studio Marketplace's terms say its extensions may be used only with "In-Scope Products and Services": Visual Studio, VS Code, GitHub Codespaces, Azure DevOps and their successors. Some extensions add their own limit: C# Dev Kit may be used only with VS Code, vscode.dev and Codespaces | The terms (January 2025 copy on nuget.org) and the C# Dev Kit license. Every fork in the survey installs from **Open VSX**, the Eclipse Foundation's open registry, instead (survey file `16`) |
| **What matters most comes through anyway.** Zed has LSP and DAP built in, so language servers made for VS Code work in it. Zed itself publishes a fork of `vscode-langservers-extracted`, the HTML, CSS, JSON and ESLint servers taken out of VS Code | npm: `@zed-industries/vscode-langservers-extracted` |

**Would it have been a boon?** For users, yes: the commentary counts roughly 600 to 1,000 Zed extensions
against VS Code's 60,000 to 100,000 (secondary sources, which disagree). For Zed, Claude judges that it would
have cost what made Zed itself. Running VS Code's extensions well means carrying VS Code's API, its runtime
and its web engine. Then the editor is Theia, or a fork of VS Code with a new window. Sobo also said Zed's
first beta was deliberately "not extensible". He framed extensibility as a later step, as the iPhone added
apps after launch (Changelog interview).

## 3. What a VS Code extension is made of

This decides what can be wrapped cheaply. One extension is usually a mix of three layers.

| Layer | What it is | Examples | Runs code? |
|---|---|---|---|
| **A. Declarations** in `package.json`'s `contributes` field | "static declarations … without code execution" (VS Code's docs): `languages` (with a `language-configuration.json` of comments, brackets and indent rules), `grammars` (TextMate), `snippets`, `themes`, `iconThemes`, `keybindings`, `configuration`, `debuggers`, `commands`, `menus` | Most color themes are only this. So are many language extensions for a small language: a grammar, snippets and a configuration file | No |
| **B. A launcher for a server** | A few lines of JavaScript that start a language server with `vscode-languageclient`, or name a debug adapter | rust-analyzer's extension, and many others. The server is a separate program | Only to start it |
| **C. Code against the vscode API** | Commands, decorations, tree views, webviews, terminals, source control, notebooks, custom editors | GitLens, Git Graph, Todo Tree, Error Lens, Live Share | Yes, all of it |

Some things follow from this:

- **Layer A can be read by any program.** It is JSON, plus TextMate grammar files.
- **Layer B's server can be run by any LSP or DAP client.** But how to start it (its path, its arguments, its
  settings) is written in JavaScript, not declared. So each server needs a small recipe of its own, as Zed's
  and Neovim's language setups have. This is the "wrapping" that every editor already does.
- **Layer C is where the extensions users name live**, and the ones most wanted for a one-language IDE are
  mostly layer C. A Git history view, a to-do list and error text at the end of the line all need the API,
  and Git Graph needs a webview too.

## 4. The ways to use VS Code extensions, from cheapest to dearest

### 4.1 Read layer A from a `.vsix` (no JavaScript)

A `.vsix` is a zip. The IDE would read `package.json` and the files it names, and take:

- **Color themes.** Map TextMate scopes and VS Code's workbench color keys to the IDE's theme. VS Code
  themes color by TextMate scope, so for code colors the IDE needs a table from Tree-sitter capture names
  (`@keyword`, `@string`) to scopes. Zed's ports of VS Code's themes show this can be done (Zed's extension
  page "VS Code Classic Themes", which ports "all 19 built-in Visual Studio Code color themes").
- **Snippets.** VS Code's snippet syntax (`$1`, `${2:default}`, `$0`) is the same one LSP uses for
  completion, which the IDE needs anyway.
- **Language configuration**: comment tokens, bracket pairs, auto-closing pairs, indent rules.
- **Icon themes**, for the Files panel.
- **Keymaps.** Keymap extensions are mostly declarations of `keybindings`.

Where they come from: a `.vsix` the user downloads, or Open VSX's API. Not Microsoft's marketplace (§2).

**Cost:** small, and no code from the extension runs. **What it gives:** the themes and keymaps people
bring from VS Code. For BASIC, it gives nothing the IDE does not already have.

### 4.2 Use TextMate grammars

For languages the IDE does not know, or to accept a QB64 grammar written for VS Code. The IDE's editor paints
only with Tree-sitter today (`README.md`, "What is not done"). A TextMate grammar needs a second engine:

- `syntect` with the `syntect-tmlanguage` bridge loads `.tmLanguage.json`. Its README lists gaps: no
  `begin`/`while` rules (VS Code's Markdown grammar needs them), `\G` never matches with the Oniguruma
  backend, and no injections by selector.
- `giallo` says it gives "the same output as VSCode". It was not looked at closely.
- The engine must also feed `gpui-kit`'s editor, which expects Tree-sitter's output. Whether it takes
  another source of highlights was not checked.

**Cost:** medium, and a second way to color code, against the IDE study's rule 7, "one obvious way". For an
IDE of one language, the case is weak. BASIC gets a Tree-sitter grammar either way.

### 4.3 Run any LSP or DAP server (already true)

The IDE talks LSP to `qb64rust lsp` and will talk DAP to `qb64rust dap`. A setting that names a server
program for a file type would let any language server run, including the ones taken out of VS Code
extensions. **Cost:** small. **But** it makes the IDE an editor of many languages, which the IDE study does
not aim for.

### 4.4 Run the real extension host beside the IDE (a bridge)

VS Code runs extensions in a separate process, the extension host, which talks to the window over an RPC
protocol. The host is in Code-OSS, under the MIT license. A bridge would:

1. ship Node or Bun, and VS Code's extension host built from a tagged Code-OSS checkout;
2. start it as a child process;
3. answer its calls in Rust, for the parts of the API the IDE supports. For example, it would show a status
   bar item, add a command to the command list, or draw a decoration.

**This has been done on gpui.** RSCode (`rokartur/rscode`, Apache 2.0) "implements the VS Code 1.151.0
workbench, editor and services in Rust with GPUI", and "Extensions run unchanged in VS Code's extension host on
Bun". Its README counts "Extension API: 57 verified, 2 with gaps, 31 left out" and puts the most open gaps in
webviews. Openapps.pro's page on it says it talks to the host over "a Unix socket with upstream's framing and
RPC protocol". It was about a month old on 2026-12-21, with a release on 2026-12-13.

Two other projects take a different route. DSCode (Tauri, MIT) and Land (Tauri, with a Node host called
Cocoon) bridge to Rust over their own IPC. Whether they run VS Code's own host code or rebuild the API was
not clear from their pages.

**What a bridge costs, and keeps costing** (Claude's reading):

- **A runtime in the install**: Node or Bun, plus the host. The size was not measured.
- **The host's protocol is VS Code's internal one, not a published standard**, and VS Code releases
  monthly. RSCode pins a tag (1.151.0) and moves with it. The bridge would have to follow, or extensions
  that need newer APIs would refuse to load. That the protocol has no compatibility promise is from memory,
  not checked.
- **Each API area answered in Rust is a feature of the IDE**: its look, its keys, its tests. An extension
  that calls an area left out fails at that call.
- **Webviews need a web engine.** gpui has none. On Windows, WebView2 is present on current systems (from
  memory, not checked). RSCode uses "the platform web engine".
- **Extensions run unsandboxed** with the user's rights, as they do in VS Code. DSCode sandboxes its host
  per platform. That is a fourth piece of work.

**What it gives:** layer C extensions, the ones users name. With RSCode's counts (57 of 90 API areas
verified for a full port), the IDE would answer far fewer at first. So "VS Code extensions work" would be
true only for some, and users would find out which by trying.

### 4.5 Rebuild the vscode API in another language

This is what Theia and coc.nvim did. coc.nvim's own wiki says that VS Code extensions "can't be used by
coc.nvim", so its extensions are ports. One example is coc-java, a fork of vscode-java. **This is the
dearest way and the most fragile**, and it is not considered further.

### 4.6 Become a fork of VS Code

This is ruled out by the user's decision of 2026-12-21: the IDE is built on gpui. The IDE survey also found
that a fork without a company behind it fails. Void archived its fork in 2026 (survey file `50`).

## 5. Other editors' plugins

| System | What a plugin is | Could the IDE use them? |
|---|---|---|
| **Zed** | A WebAssembly component in Rust, against a versioned WIT interface (`zed_extension_api`). Most extensions are declarative: themes, icon themes, snippets, and languages as **Tree-sitter grammars with query files**. "Only language server, context server and debugger extensions require the presence of custom Rust" (Zed's docs) | **Their grammars and queries, directly**, since the IDE's editor is also Tree-sitter on gpui. Running their WebAssembly would mean implementing Zed's WIT interface. Possible, but it ties the IDE to Zed's choices. Their licenses are each extension's own |
| **Neovim** | Lua, run inside Neovim | Only by running a real Neovim beside the IDE. vscode-neovim does this in VS Code: "a fully embedded Neovim instance". Its own README warns that plugins with visual effects cause artifacts, and recommends an empty configuration. It gives modal editing more than plugins. The IDE study has no modes (rule 2) |
| **Sublime Text, TextMate** | Python plugins (Sublime) and syntax definitions | The syntax files, like layer A (`syntect` reads `.sublime-syntax` natively). Not the Python plugins, whose API belongs to Sublime |
| **JetBrains** | JVM code against the IntelliJ Platform | No. The platform is the plugin's world |
| **Emacs, Vim** | Emacs Lisp, Vimscript | No, except by embedding the editor |
| **Lapce** | WASI modules | Like Zed's, with a smaller set of plugins |

**The pattern:** declarative files carry over cheaply between editors. Code carries over only with its whole
host. The one host that is a published standard is the protocol: LSP, DAP, and for agents ACP and MCP.

## 6. The IDE's own plugin system, when it comes

A design sketch for later, not a plan.

- **WebAssembly components with a WIT interface, run in Wasmtime off the window's thread**, as Zed does.
  This gives a sandbox, plugins in any language that compiles to it, and a versioned interface.
- **Declarative first.** A theme, a snippet set or a keymap is a file, not code, in the same formats as
  §4.1. Then a VS Code theme and the IDE's own theme are the same kind of thing.
- **BASIC as a plugin language.** QB64Rust compiles BASIC to WebAssembly (`--target wasm`). That target is
  built for the browser through Emscripten, not as a WASI component, so plugins in BASIC would need
  compiler work. It is worth a line in the IDE study's "Later" row, because a BASIC IDE that BASIC can
  extend is a fair claim no other BASIC IDE in the survey makes.
- **The first plugin points come from features**, not from a framework (rule 9): a theme, a snippet set, a
  tool in the Tools menu that runs a program on the open file, a panel.

## 7. Recommendation

Claude's, for the panel's view in §8 and the user's ruling in §9.

1. **Now: nothing new.** The IDE keeps all its knowledge of BASIC in `qb64rust lsp` and `qb64rust dap`
   (rule 8). That is also what keeps the VS Code extension and the IDE equal.
2. **The first plugin step is layer A** (§4.1): VS Code themes, icon themes, snippets, keymaps and language
   configuration, read from a `.vsix` or from Open VSX. No code runs. Themes are in step 1 of the IDE
   study's §8. Layer A could join them there, or come in a later step as an addition to them.
3. **Take Zed's Tree-sitter grammars where the IDE needs other languages**, for example to color C++ when
   showing the generated code (rule 5, "never hide the program").
4. **The IDE's own plugins are WebAssembly components** (§6), declarative first.
5. **A bridge to real VS Code extensions (§4.4) gets a prototype before any decision.** The prototype is one
   VS Code extension of layer C run through VS Code's extension host on Bun, with RSCode's approach read
   first. Todo Tree is a good candidate: it uses commands, a tree view and decorations, and no webview. The
   prototype must measure:
   - the size the runtime and host add to the install;
   - the time to start the host, and whether the IDE's start is untouched (the host starts only when an
     extension is installed);
   - the number of API areas the one extension touches, and how many Rust handlers that took;
   - what changed when the host was moved from one VS Code release to the next.

   If it is built, the bridge is an optional download and off by default. The installer stays small, and the
   IDE stays whole without it (rule 4 is about what BASIC needs, which the bridge is not).
6. **Not recommended:** rebuilding the vscode API (§4.5), a second highlighting engine for TextMate grammars
   (§4.2), or embedding Neovim (§5).

## 8. The panel

The usual roles, plus a **security engineer**, since a plugin is code from strangers running with the user's
rights, and a **UX designer**, since a plugin that half works is a confusing experience.

- **Pragmatic engineer.** Layer A is a few days of Claude's time and gives people their VS Code theme on day
  one. The bridge is weeks, and then a monthly duty to follow VS Code's releases, forever. Do the first. Run
  the prototype before arguing about the second.
- **QB64 engineer.** QB64pe users do not come with VS Code extensions. They come with `.bas` files and F5. The
  extensions they would miss are general ones: a theme, Git, a to-do list. The IDE study already plans Git
  and history.
- **Compiler and languages engineer.** The protocol route has already won the part that matters to a
  compiler. A bridge adds nothing for BASIC, since the server already serves both editors.
- **Rust engineer.** Answering the host's RPC in Rust is ordinary work. The risk is the shape of the API:
  VS Code's API assumes VS Code's widgets, so each area answered pulls a widget into the IDE that looks like
  VS Code's. RSCode is Apache 2.0, so its code could be read and perhaps taken with notice. Whether to take
  it needs a ruling (§9 question 3).
- **Test engineer.** A bridge needs a corpus of real extensions run on every bump of VS Code's release, with
  each one's expected behavior recorded. Without that corpus, "works with VS Code extensions" cannot be
  kept true.
- **Security engineer.** Layer A runs no code, and its files are parsed by our code only. Wasm plugins are
  sandboxed. A bridge runs JavaScript with full rights, as VS Code does. If it comes, it must be opt-in, it
  must install only from Open VSX or a file, and each extension must be installed on purpose, never pulled
  in by a project.
- **UX designer.** An extension that installs and then does nothing, because its API area was left out, is
  worse than no extension. The bridge would need a list of what works, shown before install.

**The panel's recommendation:** §7 as written. Layer A when themes are built, Wasm for the IDE's own plugins,
and a measured prototype before any decision on a bridge. Nobody on the panel would build the bridge first.

## 9. Questions for the user

1. **Is layer A (themes, snippets, keymaps from VS Code extensions) the first plugin step?** The panel
   recommends yes, after step 1's own themes.
2. **Should a bridge prototype (§7 item 5) go on the list**, and if so, now or after the IDE's step 1? The
   panel recommends after step 1, since it competes with the everyday window for time and changes nothing
   for BASIC.
3. **RSCode is Apache 2.0 and built on gpui. Is its code reference only, or may pieces be taken with its
   notice?** This would be a new row in QB64Rust's `docs\rules\other-projects.md`, which has tiers for
   other projects' code. The panel recommends reference only until a bridge is decided.
4. **Plugins in BASIC** (§6): worth a row in the IDE study's "Later" list? It needs a WASI target in the
   compiler.

## 10. Sources

- Zed, extensions: <https://zed.dev/docs/extensions>, <https://zed.dev/docs/extensions/developing-extensions>;
  "Life of a Zed Extension: Rust, WIT, Wasm", <https://zed.dev/blog/zed-decoded-extensions>; comparison with
  VS Code, <https://zed.dev/compare/vscode>; VS Code Classic Themes,
  <https://zed.dev/extensions/vscode-classic-themes>.
- Nathan Sobo on Atom's extensions and Zed's Wasm: Changelog Interviews #531, <https://changelog.com/podcast/531>,
  and Changelog & Friends #33, <https://changelog.com/friends/33> (through search extracts; which episode
  holds each quote was not checked).
- Extension counts and the cost of VS Code's extension process (secondary):
  <https://devtoolswatch.com/en/zed-vs-vscode-2026>, <https://kanopylabs.com/blog/zed-vs-cursor-vs-vscode>.
- Marketplace terms: <https://www-1.nuget.org/policies/Terms> (the Visual Studio Marketplace and NuGet.org
  terms, January 2025); C# Dev Kit license,
  <https://marketplace.visualstudio.com/items/ms-dotnettools.csdevkit/license>; Open VSX FAQ,
  <https://www.eclipse.org/legal/open-vsx-registry-faq/>.
- VS Code's contribution points: <https://code.visualstudio.com/api/references/contribution-points>;
  extension anatomy, <https://code.visualstudio.com/api/get-started/extension-anatomy>.
- Theia: <https://github.com/eclipse-theia/theia/blob/master/doc/Plugin-API.md>,
  <https://theia-ide.org/docs/extensions>.
- RSCode: <https://github.com/rokartur/rscode> (README), <https://openapps.pro/apps/rscode>.
- DSCode: <https://github.com/dipankar/dscode> (served as `dmware-net/dscode`). Land:
  <https://github.com/CodeEditorLand>.
- coc.nvim: its wiki, "Using coc extensions", and <https://www.npmjs.com/package/coc-java>.
- vscode-langservers-extracted, and Zed's fork:
  <https://unpkg.com/@zed-industries/vscode-langservers-extracted@4.10.6/README.md>.
- vscode-neovim: <https://github.com/vscode-neovim/vscode-neovim>.
- TextMate engines: <https://docs.rs/syntect-tmlanguage>, <https://docs.rs/crate/giallo/0.3.0>,
  <https://github.com/microsoft/vscode-textmate>.

## 11. Not checked

- No statement by Zed of why it chose not to host VS Code extensions was found. §2 is pieced together.
- That VS Code's extension-host protocol carries no compatibility promise between releases (from memory).
- WebView2's presence on current Windows systems (from memory).
- Whether `gpui-kit`'s editor accepts highlights from anything other than Tree-sitter.
- RSCode's numbers are its own README's. Its benchmark was not checked. DSCode's and Land's claims are their
  own.
- The license of `zed_extension_api` and of Zed's grammar extensions, each of which has its own.
- The install size of Node or Bun plus the extension host.
