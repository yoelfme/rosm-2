# Establish the Python tutorial and TurtleBot3 lab requirements

ID: 01
Parent: [Native macOS robotics learning with Python-first ROS 2 compatibility](../map.md)
Type: research
Labels: wayfinder:research
Status: claimed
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

