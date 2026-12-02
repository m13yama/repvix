mod common;
use common::*;
use repvix::manifest::Manifest;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};
use tempfile::tempdir;

fn terminal(root: &Path, args: &[&str], reply: &str) -> Output {
    // Both supported platforms provide Python's standard pseudo-terminal interface.
    Command::new("python3")
        .current_dir(root)
        .args([
            "-c",
            r#"
import os, pty, subprocess, sys
master, slave = pty.openpty()
os.write(master, sys.argv[1].encode())
child = subprocess.run(sys.argv[2:], stdin=slave, timeout=10)
sys.exit(child.returncode)
"#,
            reply,
            env!("CARGO_BIN_EXE_repvix"),
        ])
        .args(args)
        .output()
        .unwrap()
}

fn init(root: &Path) {
    successful(repvix(root, &["init", "--name", "demo"]));
}

fn register(root: &Path, name: &str) -> std::path::PathBuf {
    let remote = create_repository(&root.join("sources"), name, "develop");
    successful(repvix(root, &["add", remote.to_str().unwrap()]));
    remote
}

#[test]
fn selection_is_separate_from_definitions_and_checkout_is_read_only_for_worktrees() {
    let d = tempdir().unwrap();
    let root = d.path();
    init(root);
    let def = root.join("manifests/default.yaml");
    let original = fs::read(&def).unwrap();
    assert!(!repvix(root, &["init"]).status.success());
    assert_eq!(fs::read(&def).unwrap(), original);
    register(root, "api");
    fs::copy(&def, root.join("manifests/team.yaml")).unwrap();
    let state = root.join(".repvix/state.yaml");
    fs::remove_file(&state).unwrap();
    let names = successful(repvix(root, &["manifest", "list"]));
    assert!(names.contains("team") && !names.contains('*'));
    assert!(!repvix(root, &["list"]).status.success());
    successful(repvix(
        &root.join("repos"),
        &["manifest", "checkout", "team"],
    ));
    assert!(successful(repvix(root, &["manifest", "list"])).contains("* team"));
    assert!(successful(repvix(root, &["list"])).contains("api"));
    assert!(successful(repvix(root, &["status"])).contains("not cloned"));
    assert!(!root.join("repos/api").exists());
    assert!(!repvix(root, &["remove", "api", "unknown"]).status.success());
    assert_eq!(Manifest::load(root, "team").unwrap().repos.len(), 1);
    successful(repvix(root, &["remove", "--regex", "^api$"]));
    assert!(Manifest::load(root, "team").unwrap().repos.is_empty());
    assert_eq!(Manifest::load(root, "default").unwrap().repos.len(), 1);
    assert!(
        !repvix(root, &["manifest", "checkout", "../default"])
            .status
            .success()
    );
    fs::remove_file(root.join("manifests/team.yaml")).unwrap();
    assert!(!repvix(root, &["list"]).status.success());
}

#[test]
fn schema_rejects_invalid_types_keys_paths_and_revisions() {
    let d = tempdir().unwrap();
    let root = d.path();
    init(root);
    successful(repvix(
        root,
        &["add", "https://example.org/api.git", "--branch", "main"],
    ));
    let file = root.join("manifests/default.yaml");
    let good = fs::read_to_string(&file).unwrap();
    for (before, after) in [
        ("version: 1", "version: 2"),
        ("strict: false", "strict: \"false\""),
        ("strict: false", "strict: false\nstrict: true"),
        ("strict: false", "unknown: true"),
        ("name: demo", "name: 3"),
        ("branch: main", "branch: HEAD"),
        ("commit: HEAD", "commit: null"),
        ("commit: HEAD", "commit: 12345"),
        ("commit: HEAD", "commit: main"),
        ("commit: HEAD", ""),
        ("destination: api", "destination: ../api"),
        ("destination: api", "destination: dir//api"),
        ("destination: api", "destination: other"),
        ("destination: api", "destination: /api"),
    ] {
        assert!(good.contains(before));
        fs::write(&file, good.replace(before, after)).unwrap();
        assert!(
            !repvix(root, &["list"]).status.success(),
            "accepted {after}"
        );
    }
    let empty_yaml =
        "version: 1\nstrict: false\nworkspace: {name: demo, base_path: repos}\nrepos: null\n";
    fs::write(&file, empty_yaml).unwrap();
    assert!(!repvix(root, &["list"]).status.success());
    fs::write(&file, good).unwrap();
    let state = root.join(".repvix/state.yaml");
    for invalid in [
        "version: 1\n",
        "version: 2\nactive_manifest: default",
        "version: 1\nactive_manifest: 9",
        "version: 1\nactive_manifest: default\nx: 1",
    ] {
        fs::write(&state, invalid).unwrap();
        assert!(!repvix(root, &["manifest", "list"]).status.success());
    }
    fs::write(&state, "version: 1\nactive_manifest: null\n").unwrap();
    successful(repvix(root, &["manifest", "list"]));
    assert!(!repvix(root, &["list"]).status.success());
}

#[test]
fn exports_are_interactive_complete_and_never_overwrite() {
    let d = tempdir().unwrap();
    let root = d.path();
    init(root);
    register(root, "api");
    assert!(!repvix(root, &["manifest", "export", "ci"]).status.success());
    assert!(!root.join("manifests/ci.yaml").exists());
    assert!(
        !terminal(root, &["manifest", "export", "pin"], "y\n")
            .status
            .success()
    );
    successful(terminal(root, &["manifest", "export", "copy"], "\n"));
    successful(repvix(root, &["clone"]));
    let api = root.join("repos/api");
    let oid = git(&api, &["rev-parse", "HEAD"]);
    let pin = terminal(root, &["manifest", "export", "pin"], "invalid\nY\n");
    assert!(String::from_utf8_lossy(&pin.stderr).contains("Enter y or n"));
    successful(pin);
    for (name, flag) in [("automatic", "--pin"), ("definition", "--copy")] {
        successful(repvix(root, &["manifest", "export", name, flag]));
        let saved = Manifest::load(root, name).unwrap();
        assert_eq!(
            saved.repos[0].revision.commit,
            if flag == "--pin" {
                oid.as_str()
            } else {
                "HEAD"
            }
        );
    }
    let yaml = root.join("manifests/pin.yaml");
    let saved = fs::read_to_string(&yaml).unwrap();
    assert!(saved.contains(&format!("commit: \"{oid}\"")), "{saved}");
    assert!(
        !terminal(root, &["manifest", "export", "pin"], "n\n")
            .status
            .success()
    );
    assert_eq!(fs::read_to_string(&yaml).unwrap(), saved);
    assert!(successful(repvix(root, &["manifest", "list"])).contains("* default"));
    fs::write(api.join("untracked"), "data").unwrap();
    for answer in ["y\n", "n\n"] {
        assert!(
            !terminal(root, &["manifest", "export", "dirty"], answer)
                .status
                .success()
        );
        assert!(!root.join("manifests/dirty.yaml").exists());
    }
    git(&api, &["add", "untracked"]);
    assert!(
        !terminal(root, &["manifest", "export", "dirty"], "y\n")
            .status
            .success()
    );
    git(&api, &["reset", "--", "untracked"]);
    fs::remove_file(api.join("untracked")).unwrap();
    fs::write(api.join("tracked.txt"), "modified").unwrap();
    assert!(
        !terminal(root, &["manifest", "export", "dirty"], "n\n")
            .status
            .success()
    );
    assert!(
        !terminal(root, &["manifest", "export", "eof"], "\u{4}")
            .status
            .success()
    );
    assert!(!root.join("manifests/eof.yaml").exists());
}

#[test]
fn sync_fast_forwards_protects_local_commits_and_restores_pins() {
    let d = tempdir().unwrap();
    let root = d.path();
    init(root);
    let remote = register(root, "api");
    successful(repvix(root, &["clone"]));
    successful(terminal(root, &["manifest", "export", "tested"], "y\n"));
    let api = root.join("repos/api");
    let first = git(&api, &["rev-parse", "HEAD"]);
    fs::write(remote.join("tracked.txt"), "upstream\n").unwrap();
    commit(&remote);
    let second = git(&remote, &["rev-parse", "HEAD"]);
    successful(repvix(root, &["clone"]));
    assert_eq!(git(&api, &["rev-parse", "HEAD"]), first);
    successful(repvix(root, &["sync"]));
    assert_eq!(git(&api, &["rev-parse", "HEAD"]), second);
    fs::write(api.join("tracked.txt"), "local\n").unwrap();
    commit(&api);
    let local = git(&api, &["rev-parse", "HEAD"]);
    assert!(!repvix(root, &["sync"]).status.success());
    assert_eq!(git(&api, &["rev-parse", "main"]), local);
    successful(repvix(root, &["manifest", "checkout", "tested"]));
    successful(repvix(root, &["sync"]));
    assert_eq!(git(&api, &["rev-parse", "HEAD"]), first);
    assert_eq!(git(&api, &["branch", "--show-current"]), "");
    assert_eq!(git(&api, &["rev-parse", "main"]), local);
}

#[test]
fn strict_preflight_catches_conflicts_before_any_worktree_changes() {
    let d = tempdir().unwrap();
    let root = d.path();
    init(root);
    let a = register(root, "a");
    let b = register(root, "b");
    successful(repvix(root, &["clone"]));
    let original = git(&a, &["rev-parse", "HEAD"]);
    for repo in [a, b] {
        fs::write(repo.join("tracked.txt"), "upstream").unwrap();
        commit(&repo);
    }
    fs::write(root.join("repos/b/tracked.txt"), "mine").unwrap();
    let mut manifest = Manifest::load(root, "default").unwrap();
    manifest.strict = true;
    manifest.save(root, "default", false).unwrap();
    assert!(!repvix(root, &["sync"]).status.success());
    assert_eq!(git(&root.join("repos/a"), &["rev-parse", "HEAD"]), original);
    assert_eq!(
        fs::read_to_string(root.join("repos/b/tracked.txt")).unwrap(),
        "mine"
    );
    manifest.strict = false;
    manifest.save(root, "default", false).unwrap();
    assert!(!repvix(root, &["sync"]).status.success());
    assert_ne!(git(&root.join("repos/a"), &["rev-parse", "HEAD"]), original);
    successful(repvix(root, &["remove", "b"]));
    assert!(successful(repvix(root, &["status"])).contains("unregistered"));
    successful(repvix(root, &["sync"]));
}

#[test]
fn all_missing_recovery_rolls_back_and_normal_clone_retries() {
    let d = tempdir().unwrap();
    let root = d.path();
    init(root);
    register(root, "a");
    register(root, "b");
    let mut manifest = Manifest::load(root, "default").unwrap();
    manifest.repos[1].revision.branch = "missing".into();
    manifest.save(root, "default", false).unwrap();
    let failed = terminal(root, &["clone"], "y\n");
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains("Roll back all new clones"));
    assert_eq!(fs::read_dir(root.join("repos")).unwrap().count(), 0);
    assert!(!terminal(root, &["clone"], "\n").status.success());
    assert!(root.join("repos/a/.git").exists());
    assert!(!root.join("repos/b").exists());
    manifest.repos[1].revision.branch = "main".into();
    manifest.save(root, "default", false).unwrap();
    assert!(!repvix(root, &["clone", "--recover"]).status.success());
    assert!(!root.join("repos/b").exists());
    let mixed = terminal(root, &["clone"], "\u{4}");
    assert!(!String::from_utf8_lossy(&mixed.stderr).contains("Roll back"));
    successful(mixed);
}

#[test]
fn partial_import_preserves_success_and_completion_matches_cli() {
    let d = tempdir().unwrap();
    let root = d.path();
    init(root);
    let api = create_repository(&root.join("repos"), "api", "develop");
    git(
        &api,
        &["remote", "add", "origin", "https://example.org/api.git"],
    );
    assert!(
        !repvix(root, &["import", "repos/absent", "repos/api"])
            .status
            .success()
    );
    assert!(successful(repvix(root, &["list"])).contains("api"));
    assert!(
        !repvix(
            root,
            &["import", "repos/api", "repos/other", "--url", "one"]
        )
        .status
        .success()
    );
    let completions = successful(repvix(d.path(), &["completions", "bash"]));
    assert!(completions.contains("manifest list") && completions.contains("complete -F _repvix"));
    for args in [
        vec!["exec"],
        vec!["command"],
        vec!["run"],
        vec!["checkout"],
        vec!["branch"],
        vec!["sync", "--rebase"],
        vec!["manifest", "export", "x", "--pin", "--copy"],
    ] {
        assert!(!repvix(root, &args).status.success());
    }
}

#[test]
fn published_snapshot_recovers_into_a_fresh_workspace() {
    let d = tempdir().unwrap();
    let root = d.path();
    init(root);
    let remote = register(root, "api");
    let oid = git(&remote, &["rev-parse", "HEAD"]);
    successful(repvix(root, &["clone", "--recover"]));
    successful(repvix(root, &["manifest", "export", "tested", "--pin"]));
    let fresh = tempdir().unwrap();
    let defs = fresh.path().join("manifests");
    fs::create_dir(&defs).unwrap();
    fs::copy(root.join("manifests/tested.yaml"), defs.join("tested.yaml")).unwrap();
    successful(repvix(fresh.path(), &["manifest", "checkout", "tested"]));
    successful(repvix(fresh.path(), &["clone", "--recover"]));
    let api = fresh.path().join("repos/api");
    assert_eq!(git(&api, &["rev-parse", "HEAD"]), oid);
    assert_eq!(git(&api, &["branch", "--show-current"]), "");
    assert_eq!(
        fs::read_to_string(api.join("tracked.txt")).unwrap(),
        "main\n"
    );
    assert_eq!(git(&api, &["status", "--porcelain"]), "");
    assert!(
        !repvix(fresh.path(), &["clone", "--recover"])
            .status
            .success()
    );
}

#[test]
fn recovery_undoes_publication_when_a_parent_clone_occupies_a_nested_destination() {
    let d = tempdir().unwrap();
    let root = d.path();
    init(root);
    let parent = register(root, "parent");
    fs::write(parent.join("child"), "occupied").unwrap();
    git(&parent, &["add", "child"]);
    commit(&parent);
    let child = create_repository(&root.join("sources"), "child", "develop");
    successful(repvix(
        root,
        &["add", child.to_str().unwrap(), "--path", "parent"],
    ));
    assert!(!repvix(root, &["clone", "--recover"]).status.success());
    assert_eq!(fs::read_dir(root.join("repos")).unwrap().count(), 0);
    assert_eq!(
        fs::read_to_string(parent.join("child")).unwrap(),
        "occupied"
    );
    successful(repvix(root, &["remove", "child"]));
    successful(repvix(root, &["clone", "--recover"]));
}

#[test]
fn concurrent_registration_preserves_each_update_and_initialization_can_be_retried() {
    let d = tempdir().unwrap();
    let root = d.path();
    fs::create_dir(root.join(".gitignore")).unwrap();
    assert!(!repvix(root, &["init"]).status.success());
    assert!(!root.join("manifests/default.yaml").exists());
    assert!(!root.join(".repvix/state.yaml").exists());
    fs::remove_dir(root.join(".gitignore")).unwrap();
    fs::write(root.join(".gitignore"), "*.cache").unwrap();
    init(root);
    let ignore = fs::read_to_string(root.join(".gitignore")).unwrap();
    assert!(
        ignore.contains("*.cache\n") && ignore.contains("/.repvix/") && ignore.contains("/repos/")
    );
    std::thread::scope(|scope| {
        for n in 0..8 {
            scope.spawn(move || {
                successful(repvix(
                    root,
                    &[
                        "add",
                        &format!("https://example.org/r{n}.git"),
                        "--branch",
                        "main",
                    ],
                ));
            });
        }
    });
    assert_eq!(Manifest::load(root, "default").unwrap().repos.len(), 8);
}

#[test]
fn mismatched_origins_warn_or_stop_before_placing_any_clone() {
    let d = tempdir().unwrap();
    let root = d.path();
    init(root);
    register(root, "a");
    successful(repvix(root, &["clone"]));
    let a = root.join("repos/a");
    git(
        &a,
        &[
            "remote",
            "set-url",
            "origin",
            "https://example.org/other.git",
        ],
    );
    register(root, "b");
    let mut manifest = Manifest::load(root, "default").unwrap();
    manifest.strict = true;
    manifest.save(root, "default", false).unwrap();
    let status = successful(repvix(root, &["status"]));
    assert!(status.contains("origin mismatch") && status.contains("not cloned"));
    assert!(!repvix(root, &["clone"]).status.success());
    assert!(!root.join("repos/b").exists());

    manifest.strict = false;
    manifest.save(root, "default", false).unwrap();
    let cloned = repvix(root, &["clone"]);
    assert!(String::from_utf8_lossy(&cloned.stderr).contains("a: origin mismatch"));
    assert!(successful(cloned).contains("1 ready, 1 skipped"));
    assert!(root.join("repos/b/.git").exists());
    assert!(
        !repvix(root, &["manifest", "export", "incomplete", "--pin"])
            .status
            .success()
    );
    assert!(!root.join("manifests/incomplete.yaml").exists());
}
