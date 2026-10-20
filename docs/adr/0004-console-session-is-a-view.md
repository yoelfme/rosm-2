---
status: accepted
---

# A console session is a recorded view of the window, not an owned program

The workbench gains a Terminal tab in the run-output region. The tab opens a console session: the user's login shell with the selected runtime context exported on top, in the workspace root, with the `rosm2` command line on its path. The session is a view of the window. It has its own run record of kind "console" that holds the raw terminal output with an offset index, under the same size, delete and compression rules as every other record. Closing the session sends SIGHUP and then the existing escalation. Stop owned run and Reset never touch it.

Owned programs keep the rule that they never receive keyboard input and run with a cleared environment. A console session is a different thing with its own name, so the two rules coexist. The `rosm2` command line passes unknown verbs to `ros2` under the selected context, with the daemon off by default, and finds the selection by argument, then environment variable, then a settings entry. The window binary becomes `rosm2-app`, opened by `rosm2 open`.

The alternatives were to keep the window without any terminal, which left `ros2 service list` and `ros2 service call` outside the product during the turtlesim tutorial, or to give owned programs stdin, which would turn every recorded run into an interactive terminal and break the supervisor's clean-environment and stop guarantees. This decision accepts a second kind of record and a privacy statement that typed secrets may land in the console record, in exchange for a familiar place for people who already know ros2. It was taken in the grilling of 2026-10-20 on [issue 92](https://github.com/yoelfme/rosm-2/issues/92), with the research reports on `research/terminal-gpui` and `research/rosm2-cli` and the prototype on `prototype/terminal` as inputs. The glossary records "Console session", "Command line" and "Passthrough verb".
