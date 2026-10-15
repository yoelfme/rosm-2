# Bound the first native environment and Rust rewrite scope

ID: 05
Parent: [Native macOS robotics learning with Python-first ROS 2 compatibility](../map.md)
Type: grilling
Labels: wayfinder:grilling
Status: open
Assignee: none
Blocked by: none

## Question

What must run natively in the first usable release, on which Macs, and which dependencies may be reused?

Agree the runtime boundary for Python execution, ROS communication, physics/sensors, rendering, and UI; whether a Linux environment is allowed only as a conformance reference or also during normal use; whether existing non-Rust native dependencies are acceptable; and whether the first target is Apple Silicon simulation alone. Record the target macOS range, the role of Intel Macs and physical TurtleBot3 hardware, offline/install expectations, available development capacity, course deadline, and current simulation setup where known.

The charting conversation asks about dependency reuse and an Apple Silicon simulation-first scope. Capture the user's actual answers, leaving unanswered requirements explicit. Resolve through live discussion.

## Comments

2026-10-14 charting prompts, awaiting answers: may the Rust application reuse native libraries for ROS, physics, and asset loading; and is the first supported environment Apple Silicon simulation with no Linux VM/container during normal use (Linux allowed as a reference)? Recommendations offered: allow native dependency reuse and start with Apple Silicon simulation. The user has not yet accepted these recommendations. Intel support, physical robot support, macOS range, deadline, and current baseline remain unconfirmed.

