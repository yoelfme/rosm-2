# rosm2 verbs

This document lists every verb the `rosm2` command line knows and every ros2 verb
group it passes through, with the planned native form of each (#99, spec #94, ADR
0004). The native verbs later keep the names written here. The first word after
`rosm2` and its options is the verb; the [command line section of the workbench
document](workbench.md#command-line) holds the options, the selection lookup, the
messages and the passthrough command.

The rule, in the words of `rosm2 help`:

Every other verb passes through to ros2 unchanged, under the selected runtime context, with the daemon off by default.

"Every other verb" means every first word that is not in the native table below.
The command line does not check the word against ros2's command list; ros2 does,
and its error is printed unchanged.

## Native verbs

| Verb group | `rosm2` form | Today | Planned native form |
|---|---|---|---|
| open | `rosm2 open [workspace]` | native | `rosm2 open [workspace]` opens the window binary `rosm2-app` on the workspace (#98) with the native workers that sit beside it (`scripts/build-natives.py`, #236); until then it prints `rosm2 open is not available in this build` |
| sim | `rosm2 sim from-launch <package> <launch file> [name:=value ...] -o <file.sim.yaml> [--record <topic> ...] [--evaluate]` | native | as today: it reads the launch file as text, writes simulation configuration version 3 and the expanded robot descriptions beside it, and prints what it converted, dropped, skipped and refused (#323); `--evaluate` runs a Python launch file of the workspace through the description worker, which records the Gazebo include, `create`, `parameter_bridge` and `robot_state_publisher` and starts nothing (#324) |
| version | `rosm2 version` | native | as today |
| help | `rosm2 help` | native | as today |

`NATIVE_VERBS` in `crates/rosm2/src/command.rs` is this list. A verb is added to
this table in the same commit that adds it to the list.

## ros2 verb groups

The groups are the `ros2cli.command` entry points of the pinned prefix, ros2cli
0.32.11, as `ros2 --help` lists them there on 2026-10-20, plus `bag`, which ros2
users expect and the prefix does not hold. Each `rosm2` form takes the group's
verbs and arguments exactly as `ros2` does. "Today" is `passthrough` for every
group: the words go to `ros2` unchanged, and `--no-daemon` is appended to the
verbs that accept it unless `--daemon` was given before the verb. Nothing is
recorded.

| Verb group | `rosm2` form | Today | Planned native form |
|---|---|---|---|
| action | `rosm2 action <verb> ...` | passthrough | none planned |
| bag | `rosm2 bag <verb> ...` | passthrough | none planned |
| component | `rosm2 component <verb> ...` | passthrough | none planned |
| daemon | `rosm2 daemon <verb> ...` | passthrough | none planned |
| doctor | `rosm2 doctor ...` | passthrough | none planned |
| extension_points | `rosm2 extension_points ...` | passthrough | none planned |
| extensions | `rosm2 extensions ...` | passthrough | none planned |
| interface | `rosm2 interface <verb> ...` | passthrough | none planned |
| launch | `rosm2 launch <package> <launch file> ...` | passthrough | none planned |
| lifecycle | `rosm2 lifecycle <verb> ...` | passthrough | none planned |
| multicast | `rosm2 multicast <verb> ...` | passthrough | none planned |
| node | `rosm2 node <verb> ...` | passthrough | none planned |
| param | `rosm2 param <verb> ...` | passthrough | none planned |
| pkg | `rosm2 pkg <verb> ...` | passthrough | none planned |
| plugin | `rosm2 plugin <verb> ...` | passthrough | none planned |
| run | `rosm2 run <package> <executable> ...` | passthrough | none planned |
| security | `rosm2 security <verb> ...` | passthrough | none planned |
| service | `rosm2 service <verb> ...` | passthrough | none planned |
| topic | `rosm2 topic <verb> ...` | passthrough | none planned |
| wtf | `rosm2 wtf ...` | passthrough | none planned |

Notes on single rows:

- `bag`: the pinned prefix holds no `ros2bag` distribution, so `rosm2 bag list`
  reaches ros2 and ros2 answers `invalid choice: 'bag'` and exits 2, the same as
  `ros2 bag list` would in that prefix. The row exists so the group keeps its name
  when the prefix gains the package.
- `daemon`: the passthrough appends `--no-daemon` to the listing verbs of
  `component`, `lifecycle`, `node`, `param`, `service` and `topic`, so a passed
  verb spawns no daemon unless `--daemon` precedes the verb. `rosm2 daemon start`
  starts one on the selected domain all the same; it outlives the command and
  `rosm2 daemon stop` ends it.
- `run` and `launch`: the process they start is a child of the command line, not
  of the supervisor, so the window's ownership inventory and Stop escalation do
  not reach it. An owned form of these two needs the run-ownership decision that
  the spec lists out of scope.
- `wtf` is ros2's alias of `doctor` and keeps its own row because it is its own
  entry point.

## What is not here

The native verbs the spec lists out of scope, such as `runs list`, `start`,
`stop` and `record show`, are not planned until the run-ownership decision is
taken. When one is decided, it gets a row in the native table with the name the
decision fixes, and `NATIVE_VERBS` changes in the same commit.

## Drift test

`crates/rosm2/tests/document.rs`, module `verb_document`, reads this file. It
parses every table row and checks three things: the rows marked `native` are
exactly `NATIVE_VERBS`, in both directions; every other row says `passthrough`,
its `rosm2` form starts with the group name, and its planned form is not empty,
with a row for each group the spec names and each group in `NO_DAEMON_VERBS`; and
the passthrough sentence above is `PASSTHROUGH_RULE` from the command module, the
same constant the help text prints. The ignored test
`every_command_in_the_pinned_prefix_has_a_row` reads the `ros2cli.command` entry
points under `ROSM_NATIVE_PREFIX` and checks that each one has a row.
