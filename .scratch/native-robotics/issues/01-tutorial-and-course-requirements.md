# Establish the Python tutorial and TurtleBot3 lab requirements

ID: 01
Parent: [Native macOS robotics learning with Python-first ROS 2 compatibility](../map.md)
Type: research
Labels: wayfinder:research
Status: resolved
Assignee: yoel / tutorial-requirements research agent
Blocked by: none

## Research context

Branch: `research/tutorial-requirements`
Planned report: `docs/research/tutorial-requirements.md`
Working checkout: `.worktrees/tutorial-requirements/`
Publication: local only; no Git remote configured.

## Question

What observable behaviors, APIs, tools, and assets must ROSM-2 support to run the first course lab, and what is an honest inventory for measuring broader Jazzy tutorial coverage?

Audit the pinned course source, including the Python node, setup metadata, launch file, all three SDF worlds, and repository-level environment instructions. Separate student TODOs from platform requirements, required behavior from debugging extras, and source assertions from verified behavior. Identify simulator plugin, sensor, timing, QoS, transform, and packaging assumptions that could invalidate a minimal replacement.

Inventory the official Jazzy tutorial hierarchy from a dated source snapshot: distinguish Python-executable exercises, language-neutral CLI workflows, C++-specific examples, build tooling, visualization, and simulator integrations. Recommend a reproducible denominator and statuses for coverage; do not silently equate a Python-only subset with a majority of all tutorials.

Deliver one cited research report with a lab acceptance checklist, dependency/API table, curriculum coverage inventory, exclusions, source revisions, and unresolved facts. Documentary research is sufficient; do not complete the student's assignment or claim a successful run.

## Answer

Resolved 2026-10-14 as documentary research. The course node's core requirements are Python ROS messages, callbacks, logging, lifecycle, and simulation time around `/scan`, `/cmd_vel`, and `/clock`; preserving the supplied launch adds package/CLI tooling, Gazebo plugins and bridge processes, and external TurtleBot3 assets. The supplied node is an unfinished exercise, and the pinned repository omits the root README and Docker setup it references. A known-working baseline or independent infrastructure probe is therefore part of future validation.

The pinned official Jazzy documentation graph contains 131 reachable pages: 17 containers and 114 leaves. The report proposes 113 exercise pages after disclosing an orientation-page exclusion, but counting rules for language/OS variants and the Python-priority subset remain human decisions. Every inventory item is unmapped and untested against ROSM-2. The report includes the full leaf list and a reproduction script; this is a census, not demonstrated compatibility.

Evidence: [Python tutorial and TurtleBot3 lab requirements](../../../.worktrees/tutorial-requirements/docs/research/tutorial-requirements.md).

- Branch: `research/tutorial-requirements`
- Commit: `76964133d525c239c9dd61312e2c92081d11e41d`
- Report: `docs/research/tutorial-requirements.md`
- Publication: retained locally because no Git remote is configured; no PR or merge.

The first-lab scope choices belong to [Define the first Python TurtleBot3 compatibility contract](04-compatibility-contract.md), and the broader counting policy belongs to [Define Jazzy tutorial coverage and expansion criteria](12-tutorial-coverage-and-expansion.md). Reference provenance, missing dependencies, fidelity tolerances, and observable acceptance cases belong to [Define correctness, fidelity, and performance release gates](07-validation-and-performance.md).

