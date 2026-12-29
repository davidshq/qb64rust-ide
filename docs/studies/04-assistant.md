# 04. The assistant: open protocols, and no service of ours

**Status:** the user's decisions are made (2026-12-29); the assistant is not built. Written by Claude on 2026-12-29, at the user's
request: "look into how we do the ai assistant. i like jetbrains model where it isn't tied to their stuff, unlike VSC … i feel like there may
be some open standards/protocols we should be looking at?"

The user decided on 2026-12-29 that ACP is the only way in, that changes are made on a copy, and that a skill comes
before an MCP server (`docs\DECISIONS.md`).
The other recommendations are Claude's. They rest on the documentation in §12 and on a trial with two agents (§6).
Mockups 10 to 12 (`01-mockups\index.html`) show the assistant; §7 says what this study changes in them.

## 1. Short answer

- **Yes, there is a standard: the Agent Client Protocol (ACP).** It is to AI agents what LSP is to languages. The
  editor starts the agent as a child process and speaks JSON-RPC with it. Zed started it, and Zed and JetBrains
  govern it together. It is what makes the JetBrains model work.
- **Build one ACP client and no provider code at all.** The user then picks from the agents that speak ACP. Among
  them are Claude Agent, Codex, Gemini CLI, GitHub Copilot CLI, Cursor, Junie, Goose and OpenCode.
- **Teach the agent BASIC with a skill, not with an MCP server at first** (§5). A skill is a short text file that says
  how to check a program with `qb64rust` and where the reference is. In the trial it was enough.
- **We run no service, hold no key and take no money.** The agent does its own sign-in and its maker bills the user.
- **One catch shapes the design.** ACP does not let an editor hold back an agent's edits, and its version 2 removes
  the calls that came closest. To keep "nothing changes until Keep", the agent works on a copy of the program (§6a).

## 2. How the two IDEs do it

**JetBrains.** Its AI Assistant can be used without a JetBrains AI subscription in three ways: an ACP agent, an agent
with its maker's own account, or an API key. ACP agents come from a registry, or from a command the
user writes in `acp.json`. The IDE downloads the agent, and Node.js or Python when the agent needs it. What still
needs JetBrains' own service is cloud code completion.

**VS Code.** It has opened up in part since May 2026:

| | State |
|---|---|
| Chat with your own key or a local model | Works without a GitHub sign-in since release 1.122 (2026-05-28) |
| Suggestions while typing, semantic search | Still need a GitHub account, and a local model cannot supply them |
| ACP | Not supported. The request, microsoft/vscode#265496, has been open since 2025-09-06, with 348 reactions. Extensions by others add it |
| Microsoft's own protocol | The Agent Host Protocol (AHP), which keeps several clients in step on one agent session |

So the difference is real, though smaller than it was: JetBrains takes any agent through a shared standard, and VS
Code offers its own list and its own protocol.

## 3. The standards

| Standard | What it joins | Use for us |
|---|---|---|
| **ACP** | An editor and an agent | **Yes: the assistant panel** |
| **Agent Skills** | A tool's know-how and any agent | **Yes: a skill `qb64rust`** (§5) |
| **MCP** | An agent and its tools | **Later**, for what a command line cannot give (§5) |
| **`AGENTS.md`** | A project and any agent | **Yes, small:** a plain file of instructions. New project (step 4) could offer to write one that says "this is QB64Rust, check with `qb64rust`" |
| AHP | Several clients and one agent session | No: one window needs no such thing, and few agents speak it |
| A2A | One agent and another | No |
| LSP's `textDocument/inlineCompletion` | An editor and a source of grey text | Only if suggestions while typing are ever wanted (§8) |
| The "OpenAI-compatible" web API | A program and a model | No: using it means writing an agent of our own (§8) |

**ACP's state on 2026-12-29:**

- Version 1 is stable (release 1.26.1, 2026-12-22) and Apache-2.0. Version 2 is a preview, and its documentation tells
  clients to go on supporting version 1.
- The governance is interim: Zed and JetBrains say they are moving to an independent foundation.
- The registry lists 46 agents. 23 of them have a ready Windows program. The rest are started through Node.js or
  Python. Claude Agent, Codex, Gemini CLI and Copilot CLI are among those that need Node.js on Windows.
- Besides Zed and JetBrains, its list of clients names Qt Creator, and plugins for Neovim, Emacs, Sublime Text and
  NetBeans.

## 4. What the IDE would do

```
  QB64Rust IDE  --- ACP over stdin/stdout --->  the agent the user chose  --->  its model, there or here
       |                                              |
       |  shows text, steps, permissions              |  reads the skill, runs the command line
       |                                              v
       +---- makes the copy, compares it ------>  the copy: the program, the skill `qb64rust`
```

- **The client is the third of its kind here.** `src\lsp_client.rs` and `src\dap_client.rs` already start a program
  and exchange JSON with it. ACP's messages are one JSON object per line.
- **Write the protocol by hand, as those two are.** The official Rust crate, `agent-client-protocol`, runs its
  examples on Tokio, and the IDE uses smol. Its companion crate `agent-client-protocol-schema` holds only the types,
  and could save typing them.
- **What it needs of version 1:** `initialize`, sign-in, `session/new`, `session/prompt`, `session/cancel`, the
  updates (text, steps, changes), `session/request_permission`, and the agent's own options, such as its list of
  models. Version 2 is added beside it once agents ask for it.
- **Choosing an agent:** first the ones found on the computer, then the registry's list, then "another command" for
  anyone's own. Each download is checked against the SHA-256 in the registry, where it gives one.
- **Local models work through an agent.** OpenCode, for example, finds the models of an Ollama on the same computer.
- **No agent is preferred or preinstalled**, and the list is in alphabetical order.
- **The IDE sets the agent's mode itself.** In the trial Claude Agent started in "auto", where the agent decides what
  needs permission. The IDE should choose the mode that asks.

## 5. Teaching the agent BASIC: a skill, the command line, or MCP

**There has been a move away from MCP for tools like ours.** The complaint is that an MCP server puts the description
of every tool into the model's context at the start, while a model with a shell can run a command it reads about when it
needs it. Agent Skills came out of that: a folder with a `SKILL.md`, of which only the name and a one-line description
are loaded until a task needs it. It began at Anthropic and is now an open standard.

**Is it fixed?** In part, and not by MCP's new version:

- The context cost is fixed in the agents. Claude Code now loads only the names of an MCP server's tools and looks up the
  rest when needed. Checkly, which had recommended the command line over MCP, says there is now no big difference.
- MCP's version of 2026-07-28 is mostly about servers on the web: no handshake, no session, lists that can be cached.
  It does not say how an agent finds the right tool among many.
- One measurement, by Arize with one model on GitHub tasks: all ways were equally correct (0.83 to 0.85), and MCP cost
  more than six times as much on the hardest tasks.

**What other languages do:**

| Language | Skills | MCP server |
|---|---|---|
| Mojo | **Yes, and only skills were found.** `mojo-syntax` "corrects pretrained assumptions", as models write obsolete Mojo | None found |
| C# and .NET | Yes, `dotnet/skills`, since March 2026. "Simplicity first": well-scoped skills may make many new tools unnecessary | Not looked into |
| Python's tools (uv, ruff, ty) | Yes, and the plugin for Claude Code adds `ty` as a language server | None in the plugin |
| Dart and Flutter | Yes, since 2026 | Yes, `dart mcp-server`, which also looks into a running app. The docs present the two as complementary |
| Go | None from the Go team was found. JetBrains publishes one | Yes, `gopls mcp`, still marked experimental |
| Elixir's Phoenix | Not looked into | Yes, Tidewave, whose point is reaching into the running program |
| Rust | None from the Rust project was found | None from the Rust project was found; others wrap rust-analyzer |

The pattern: **a skill for knowledge and commands, MCP for what is alive**, such as a running program. Mojo is the
nearest to us, a language that models know little of or know wrongly.

**So, for QB64Rust:**

1. **The skill `qb64rust`** is `skills\qb64rust\SKILL.md` in QB64Rust. It says what differs from QB64 and QBasic, the
   commands to check, build and test, and where the reference is on the web. The IDE puts it into the copy it makes, so
   the user's folder stays clean, and names the reference that the installer put on disk in place of the web address.
   The same skill serves people who use an agent without our IDE.
2. **The command line made good for an agent.** Two things the trial met are in §6.
3. **`qb64rust mcp` later**, if one of these is wanted: a picture of what a program drew, the paused program's
   variables, or an assistant that has no shell.

## 6. The trial

A throwaway client of about 200 lines ran Codex and Claude Agent on this computer on 2026-12-29, with their existing
sign-ins. There were four short tasks each. The client and its logs are deleted.

| Task | Codex | Claude Agent |
|---|---|---|
| Say why `guess.bas` is silent at the end | Right | Right, with the line numbers |
| Make it say so and count the guesses, with the skill | Right, checked with `qb64rust -z` | Right, checked |
| Count words with QB64Rust's `MAP`, with the skill | Right in 48 s | Right in 25 s |
| The same without the skill | Right in 101 s | Right in 108 s |

What it showed:

- **One client serves both.** Nothing in it was special to either agent but the command that starts it.
- **A skill of 15 lines was enough** for correct code with a feature that is not in other BASICs. Both agents found it
  by themselves, Codex in `.agents\skills` and Claude Agent in `.claude\skills`. So the IDE writes it to both.
- **Without the skill, both searched this computer until they found QB64Rust's repository** and read the reference
  there. On another computer that way is closed, so these two runs do not show what an agent does without help.
- **The copy is needed.** Neither agent asked permission for anything, and neither used the editor's calls for reading
  and writing files, though the client offered them. Claude Agent changed files with shell commands, and ACP then
  reported no change at all. Only comparing the copy with the original shows every change.
- **Neither stayed in its folder.** Both read elsewhere on the disk. That is the plain warning of the next section.
- **It showed two faults of `qb64rust`, both mended in its next release.** `-z` leaves a folder `<name>.exe.qb64rust`
  beside the program, which Claude Agent stopped to delete; `--check` writes nothing. And a missing `THEN` was
  reported as "not supported yet: word `PRINT`"; the message now says that `THEN` is missing.

These are single runs with one model each. MCP was not tried, so the trial does not compare it with the skill.

## 6a. Holding changes back until Keep

Mockup 12 promises that the files on disk are untouched until Keep. The protocol does not give that by itself:

- An agent edits files itself. ACP's security page says that the agent runs with the rights of its process, that ACP
  does not sandbox it, and that its permission requests are "advisory".
- Version 1 has `fs/write_text_file`, by which an agent may ask the editor to write. Agents need not use it, and
  version 2 removes it because it was "inconsistently implemented".

| Way | What happens | For and against |
|---|---|---|
| **A. A copy** (chosen) | The IDE copies the program's folder to a scratch folder, with unsaved text in it, and starts the agent there. The Changes tab shows what differs. Keep brings a change over | The promise holds with any well-behaved agent. The user can go on typing. A line changed on both sides is a conflict to show. Large folders of pictures and sounds cost time and disk |
| B. In place, with a snapshot | The agent edits the real files. The local history keeps the version before, and Undo restores it | Simple. But files change under the user, unsaved text is not seen, and a build may meet a half-made change |
| C. Ask before each write | The agent's own permission requests | Rests on the agent asking. Many questions |

A copy is not a wall. An agent that means harm, or is misled by text it reads, can still reach the whole disk. The
panel must say so in plain words, and must not call it a sandbox.

## 7. What changes in the mockups

- **Drawing 10:** the three choices (agent, local model, own key) become one list of agents, since a local model and a
  key are things an agent uses. "What it may do" can be promised only for the IDE's own tools, so its text changes.
- **Drawing 11:** "Checked by the compiler" stays. The IDE can check the code in an answer itself, whatever the agent
  did.
- **Drawing 12:** stays, by way A. The ticks for the check and the tests stay true only when the IDE runs them itself
  on the copy.

## 8. What is left out

- **An agent of our own**, talking to models by their web APIs. It would mean prompts, tools, keys and a new adapter
  for each provider, kept up for good. The ACP agents already do it.
- **A service or an account of ours.**
- **Suggestions while typing.** ACP does not cover them. In both VS Code and JetBrains they are the part that stays
  tied to the maker's service. Not now; nothing here closes the door.

## 9. Costs and risks that stay

- **The protocol moves.** Version 1 had two releases in December alone, and version 2 is coming. Following it is
  standing work.
- **Agents differ.** Each does its optional parts in its own way, so each one we name needs a try at each release.
- **Size.** The adapters for Codex and Claude Agent took 1.3 GB together on disk, with their download cache.
- **Node.js.** Four of the best-known agents need it on Windows. JetBrains downloads it. We could do the same, or say
  that it is needed.
- **Sign-in terms are the makers'.** Anthropic's page, for one, does not let other developers offer Claude.ai login
  in their applications or route requests through a user's plan. It does let a user sign in to the unmodified Claude
  Code themselves. So the IDE never handles a sign-in: it starts the agent, and the agent does it. How each maker's
  terms treat its ACP adapter was not settled here, and is to be read before that agent is named in the IDE.
- **Text in a program can mislead an agent.** ACP says to treat what an agent writes as untrusted: no links opened and
  no commands run on its word alone.

## 10. The panel and the order

An AI-tooling engineer and a security engineer join the usual five: the topic is how agents behave, and what they may
reach.

- **Pragmatic engineer:** the skill. It is a text file, it worked, and it helps people outside the IDE too.
- **QB64 engineer:** the skill must say first what is not QB64. Agents mix the dialects.
- **Compiler engineer:** the IDE checks answers itself, with the compiler, and never shows an agent's claim as a result.
- **Rust engineer:** the client by hand on smol, and version 1 only until agents need version 2.
- **Test engineer:** a fake agent of a few lines, as a test program, drives the whole window without a network or an
  account. The skill needs a few tasks to be tried on again when it changes.
- **AI-tooling engineer:** keep the skill to what a model gets wrong, as Mojo's does. MCP when there is something alive
  to look into, such as the debugger.
- **Security engineer:** the copy, with the plain warning of §6a. The trial shows that agents do read elsewhere.

**The order recommended:**

1. The panel for questions only (mockups 10 and 11).
2. Changes, on a copy (mockup 12). It can share its list with the "Changes" of the IDE study.
3. `qb64rust mcp`, when one of its three uses in §5 is wanted.

The skill, which comes before these, is written.

## 11. Questions for the user

None is open. The user answered "A skill first, and `qb64rust mcp` later?" with yes on 2026-12-29. QB64Rust's
`studies\74`, the design of the MCP server, waits.

## 12. Sources

Read on 2026-12-29.

- ACP: <https://agentclientprotocol.com>, the pages on agents, clients, governance, related protocols, the Rust
  library, version 1's initialization, session setup, file system, tool calls, authentication and security, and
  "Migrating from v1". The releases of `agentclientprotocol/agent-client-protocol` and the `Cargo.toml` of its `rust-sdk`.
- ACP's registry: <https://cdn.agentclientprotocol.com/registry/v1/latest/registry.json>. The counts are from this file.
- JetBrains: <https://www.jetbrains.com/help/ai-assistant/acp.html>,
  <https://www.jetbrains.com/help/ai-assistant/activation-scenarios.html>. That cloud completion needs its service comes
  from a search result's summary of JetBrains' pages, not from the page itself.
- VS Code: <https://code.visualstudio.com/blogs/2026/06/18/byok-vscode>,
  <https://code.visualstudio.com/docs/agent-customization/model-providers>,
  <https://github.com/microsoft/vscode/issues/265496>. The release and date of 1.122 are from a search result for
  <https://code.visualstudio.com/updates/v1_122>.
- AHP: <https://github.com/microsoft/agent-host-protocol>.
- `AGENTS.md`: <https://agents.md>. OpenCode and Ollama: <https://opencode.ai/docs/providers>.
- LSP 3.18: <https://microsoft.github.io/language-server-protocol/specifications/lsp/3.18/specification/>.
- Anthropic's terms: <https://code.claude.com/docs/en/legal-and-compliance>.
- Agent Skills: <https://agentskills.io/home>. MCP's version of 2026-07-28:
  <https://blog.modelcontextprotocol.io/posts/2026-07-28/>. Claude Code's tool search: <https://code.claude.com/docs/en/mcp>.
- For and against MCP: <https://www.checklyhq.com/blog/mcp-vs-cli-token-efficiency/>,
  <https://arize.com/blog/mcp-vs-cli-skills-for-agents-what-our-eval-found-and-which-you-should-use/>,
  <https://www.stackone.com/blog/mcp-tool-bloat-stateless-spec/>. All three are company blogs.
- Languages: <https://github.com/modular/skills>, <https://github.com/dotnet/skills>, <https://github.com/astral-sh/agent-plugins>,
  <https://github.com/dart-lang/skills>, <https://docs.flutter.dev/ai/agent-skills>, <https://go.dev/gopls/features/mcp>,
  <https://github.com/tidewave-ai/tidewave_phoenix>. .NET's reasons:
  <https://devblogs.microsoft.com/dotnet/extend-your-coding-agent-with-dotnet-skills>, partly from a search result's summary.
  JetBrains' Go skill: <https://blog.jetbrains.com/go/2026/08/24/help-ai-coding-agents-write-up-to-date-code-with-modern-golang-skills/>,
  from a search result.
