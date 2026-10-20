---
status: accepted
---

# Keep every run record until the user deletes it, and compress with standard formats only

A run record is the retained evidence of one run: its generations, logs, journals and the bags it recorded. ROSM-2 never deletes a run record automatically. The Runs view shows the stored size of each record. The user deletes a record through an explicit action with a confirmation that lists the size and the bag names. Deleting a record removes the run's folder, including the bags that run recorded, and never touches bags referenced from outside that folder. A live run cannot be deleted.

When a run moves from live to historical, ROSM-2 compresses the record once, off the interface thread, with standard formats: zstd for logs and journals, and MCAP native chunk compression for bags recorded as MCAP. SQLite3 bags stay as recorded. The record stays readable during and after compression, and `ros2 bag info` and `ros2 bag play` open every bag unchanged.

The alternatives were automatic pruning by count or size, and a custom compression format. Automatic pruning deletes evidence silently, which the [release gates](../product/release-gates.md) G7 and C13 forbid: evidence must stay complete and auditable, and the evaluation fails closed. A custom format would break CLI parity (C16) and make the evidence depend on ROSM-2 to read. This decision accepts unbounded disk use under user control in exchange for evidence that any standard tool can open. It was taken in the grilling of 2026-10-19 and is recorded in the glossary under "Run record".
