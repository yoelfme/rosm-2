# Native graphics continuation

Disposable feasibility continuation of [native execution and owned GPUI integration](https://github.com/yoelfme/rosm-2/issues/12). The user requested continuation after the successful [Python/Jazzy runtime experiment](../native-feasibility/RESULTS.md). This is not production implementation or an adopted architecture.

Use a **two-hour maximum** starting at the first dependency fetch/build command; stop earlier on a reproducible blocker. Allow one narrow repair per failing stage, preserving failures and source revisions. Keep dependencies, caches, logs and build output in this worktree. Check download sizes and free disk before installing; keep at least 4 GiB free. Do not change global compiler selection, Xcode selection, shell profiles, security settings, or unrelated services. Do not install full Xcode or upgrade system tools as an implicit fallback.

## Current question

Can the installed Apple Command Line Tools support native GPUI with runtime Metal shader compilation, and can native Harmonic physics/rendering dependencies support the next owned-viewport probe?

The previous plan treated full Xcode/Metal compilation tools as a prerequisite. That is true for GPUI's ahead-of-time shader build path, but source inspection identified the supported `runtime_shaders` feature. Its build script stitches shader source, and its renderer uses Metal's runtime compiler. We will test this path before assuming a full Xcode installation is necessary.

## Candidate and observations

1. Pin the published `gpui` **0.2.2** crate with `default-features=false`, `font-kit`, and `runtime_shaders`, using installed Rust 1.93.0. This is the published package, not the newer Zed source snapshot previously inspected; the latter requests Rust 1.98.1. Record the crate checksum and resolved Cargo lock. Build an actual native window, verify Metal renders, and exercise a control before calling the GPUI prerequisite passed. A successful build alone is insufficient.
2. Resolve one separate native Conda/Pixi Harmonic candidate (`libgz-sim8`, `libgz-rendering8`, `libgz-sensors8`, `libgz-physics7` and tools as required), pin the actual dependency closure and inspect its disk cost before installing. Preserve the already-validated Python/Jazzy environment.
3. If dependency/runtime readiness passes, use a small declared scene with gravity/contact, a jointed body, known colored geometry and real GPU lidar/RGB/depth/IMU observations. Record backend, simulation time, frames, samples and expected physical/geometry responses. No CPU sensor substitution establishes the GPU lane.
4. The owned viewport must expose a real independently controlled rendering camera in GPUI: orbit/pan/zoom, resize, entity picking, known red/blue color check, and bounded frame ownership. A diagnostic window or static image only passes a prerequisite, not the owned-3D criterion. A copied BGRA frame path is acceptable for this probe; capture copy/display costs rather than claiming zero-copy.
5. If reached, connect the real Python command/sensor path and owned pause/resume controls; repeat short checks twice and verify cleanup. Report each stage separately. If a prerequisite blocks, preserve it and leave downstream observations unattempted.

The separate-host LAN peer remains pending an identified host. No localhost/container result passes that topology. No release performance/fidelity gates, broad compatibility claims, tutorial pass counts, or permanent runtime decisions are implied.

## Primary source evidence

- [GPUI package documentation](https://docs.rs/gpui/0.2.2/gpui/), [registry metadata](https://index.crates.io/gp/ui/gpui). The published 0.2.2 registry entry declares `runtime_shaders` and checksum `979b45cfa6ec723b6f42330915a1b3769b930d02b2d505f9697f8ca602bee707`.
- Newer inspected source shows the same mechanism: [feature dispatch](https://github.com/zed-industries/zed/blob/28d0a3547f16b9609b301b48ab363bfca649c864/crates/gpui_apple/build.rs), [runtime compiler call](https://github.com/zed-industries/zed/blob/28d0a3547f16b9609b301b48ab363bfca649c864/crates/gpui_apple/src/metal_renderer.rs), [toolchain](https://github.com/zed-industries/zed/blob/28d0a3547f16b9609b301b48ab363bfca649c864/rust-toolchain.toml). Verify the downloaded published crate before building; do not assume APIs are identical across these snapshots.
