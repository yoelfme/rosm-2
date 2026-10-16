use std::process::Command;
fn git(args: &[&str]) -> String {
    Command::new("git")
        .args(args)
        .output()
        .ok()
        .filter(|r| r.status.success())
        .map(|r| String::from_utf8_lossy(&r.stdout).trim().to_owned())
        .unwrap_or_default()
}
fn main() {
    // Worktrees keep their HEAD outside the checkout. Follow both HEAD and its ref.
    for name in ["HEAD".to_owned(), git(&["symbolic-ref", "-q", "HEAD"])] {
        if !name.is_empty() {
            println!(
                "cargo:rerun-if-changed={}",
                git(&["rev-parse", "--git-path", &name])
            );
        }
    }
    println!("cargo:rerun-if-changed=src");
    println!(
        "cargo:rustc-env=ROSM_SOURCE_REVISION={}",
        git(&["rev-parse", "HEAD"])
    );
    println!(
        "cargo:rustc-env=ROSM_SOURCE_DIRTY={}",
        !git(&["status", "--porcelain", "--untracked-files=no"]).is_empty()
    );
}
