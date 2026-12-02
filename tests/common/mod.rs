use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

pub fn successful(output: Output) -> String {
    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

pub fn repvix(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_repvix"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap()
}

pub fn git(root: &Path, args: &[&str]) -> String {
    successful(
        Command::new("git")
            .current_dir(root)
            .args(args)
            .output()
            .unwrap(),
    )
    .trim()
    .to_owned()
}

pub fn commit(repository: &Path) {
    git(repository, &["add", "tracked.txt"]);
    git(
        repository,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "--quiet",
            "--no-gpg-sign",
            "-m",
            "Update tracked file",
        ],
    );
}

pub fn create_repository(parent: &Path, name: &str, branch: &str) -> PathBuf {
    let repository = parent.join(name);
    fs::create_dir_all(&repository).unwrap();
    git(
        &repository,
        &["init", "--quiet", "--initial-branch", "main"],
    );
    fs::write(repository.join("tracked.txt"), "main\n").unwrap();
    commit(&repository);
    git(&repository, &["checkout", "-b", branch]);
    fs::write(repository.join("tracked.txt"), format!("{branch}\n")).unwrap();
    commit(&repository);
    git(&repository, &["checkout", "main"]);
    repository
}
