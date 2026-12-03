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
    successful(repvix(
        root,
        &["init", "--name", "demo", "--base-path", "repos"],
    ));
}

fn register(root: &Path, name: &str) -> std::path::PathBuf {
    let remote = create_repository(&root.join("sources"), name, "develop");
    successful(repvix(
        root,
        &["add", "--group", "fleet", remote.to_str().unwrap()],
    ));
    remote
}

#[test]
fn selection_is_separate_from_definitions_and_checkout_is_read_only_for_worktrees() {
    let d = tempdir().unwrap();
    let root = d.path();
    init(root);
    let def = root.join(".repvix/manifests/default.yaml");
    let original = fs::read(&def).unwrap();
    assert!(!repvix(root, &["init"]).status.success());
    assert_eq!(fs::read(&def).unwrap(), original);
    register(root, "api");
    fs::copy(&def, root.join(".repvix/manifests/team.yaml")).unwrap();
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
    fs::remove_file(root.join(".repvix/manifests/team.yaml")).unwrap();
    assert!(!repvix(root, &["list"]).status.success());
}

#[test]
fn schema_rejects_invalid_types_keys_paths_and_revisions() {
    let d = tempdir().unwrap();
    let root = d.path();
    init(root);
    successful(repvix(
        root,
        &[
            "add",
            "--group",
            "fleet",
            "https://example.org/api.git",
            "--branch",
            "main",
        ],
    ));
    let file = root.join(".repvix/manifests/default.yaml");
    let good = fs::read_to_string(&file).unwrap();
    for (before, after) in [
        ("version: 2", "version: 1"),
        ("- group: fleet\n  destination:", "- destination:"),
        ("group: fleet", "group: null"),
        ("group: fleet", "group: []"),
        ("group: fleet", "group: Bad/Name"),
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
        "version: 2\nstrict: false\nworkspace: {name: demo, base_path: repos}\nrepos: null\n";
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
    assert!(!root.join(".repvix/manifests/ci.yaml").exists());
    assert!(
        !terminal(root, &["manifest", "export", "pin"], "y\n")
            .status
            .success()
    );
    successful(terminal(root, &["manifest", "export", "copy"], "\n"));
    successful(repvix(root, &["clone", "--group", "fleet"]));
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
    let yaml = root.join(".repvix/manifests/pin.yaml");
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
        assert!(!root.join(".repvix/manifests/dirty.yaml").exists());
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
    assert!(!root.join(".repvix/manifests/eof.yaml").exists());
}

#[test]
fn sync_fast_forwards_protects_local_commits_and_restores_pins() {
    let d = tempdir().unwrap();
    let root = d.path();
    init(root);
    let remote = register(root, "api");
    successful(repvix(root, &["clone", "--group", "fleet"]));
    successful(terminal(root, &["manifest", "export", "tested"], "y\n"));
    let api = root.join("repos/api");
    let first = git(&api, &["rev-parse", "HEAD"]);
    fs::write(remote.join("tracked.txt"), "upstream\n").unwrap();
    commit(&remote);
    let second = git(&remote, &["rev-parse", "HEAD"]);
    successful(repvix(root, &["clone", "--group", "fleet"]));
    assert_eq!(git(&api, &["rev-parse", "HEAD"]), first);
    successful(repvix(root, &["sync", "--group", "fleet"]));
    assert_eq!(git(&api, &["rev-parse", "HEAD"]), second);
    fs::write(api.join("tracked.txt"), "local\n").unwrap();
    commit(&api);
    let local = git(&api, &["rev-parse", "HEAD"]);
    assert!(!repvix(root, &["sync", "--group", "fleet"]).status.success());
    assert_eq!(git(&api, &["rev-parse", "main"]), local);
    successful(repvix(root, &["manifest", "checkout", "tested"]));
    successful(repvix(root, &["sync", "--group", "fleet"]));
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
    successful(repvix(root, &["clone", "--group", "fleet"]));
    let original = git(&a, &["rev-parse", "HEAD"]);
    for repo in [a, b] {
        fs::write(repo.join("tracked.txt"), "upstream").unwrap();
        commit(&repo);
    }
    fs::write(root.join("repos/b/tracked.txt"), "mine").unwrap();
    let mut manifest = Manifest::load(root, "default").unwrap();
    manifest.strict = true;
    manifest.save(root, "default", false).unwrap();
    assert!(!repvix(root, &["sync", "--group", "fleet"]).status.success());
    assert_eq!(git(&root.join("repos/a"), &["rev-parse", "HEAD"]), original);
    assert_eq!(
        fs::read_to_string(root.join("repos/b/tracked.txt")).unwrap(),
        "mine"
    );
    manifest.strict = false;
    manifest.save(root, "default", false).unwrap();
    assert!(!repvix(root, &["sync", "--group", "fleet"]).status.success());
    assert_ne!(git(&root.join("repos/a"), &["rev-parse", "HEAD"]), original);
    successful(repvix(root, &["remove", "b"]));
    assert!(successful(repvix(root, &["status"])).contains("unregistered"));
    successful(repvix(root, &["sync", "--group", "fleet"]));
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
    let failed = terminal(root, &["clone", "--group", "fleet"], "y\n");
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains("Roll back all new clones"));
    assert_eq!(fs::read_dir(root.join("repos")).unwrap().count(), 0);
    assert!(
        !terminal(root, &["clone", "--group", "fleet"], "\n")
            .status
            .success()
    );
    assert!(root.join("repos/a/.git").exists());
    assert!(!root.join("repos/b").exists());
    manifest.repos[1].revision.branch = "main".into();
    manifest.save(root, "default", false).unwrap();
    assert!(
        !repvix(root, &["clone", "--group", "fleet", "--recover"])
            .status
            .success()
    );
    assert!(!root.join("repos/b").exists());
    let mixed = terminal(root, &["clone", "--group", "fleet"], "\u{4}");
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
        !repvix(
            root,
            &["import", "--group", "fleet", "repos/absent", "repos/api"]
        )
        .status
        .success()
    );
    assert!(successful(repvix(root, &["list"])).contains("api"));
    assert!(
        !repvix(
            root,
            &[
                "import",
                "--group",
                "fleet",
                "repos/api",
                "repos/other",
                "--url",
                "one"
            ]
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
        vec!["sync", "--group", "fleet", "--rebase"],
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
    successful(repvix(root, &["clone", "--group", "fleet", "--recover"]));
    successful(repvix(root, &["manifest", "export", "tested", "--pin"]));
    let fresh = tempdir().unwrap();
    let defs = fresh.path().join(".repvix/manifests");
    fs::create_dir_all(&defs).unwrap();
    fs::copy(
        root.join(".repvix/manifests/tested.yaml"),
        defs.join("tested.yaml"),
    )
    .unwrap();
    successful(repvix(fresh.path(), &["manifest", "checkout", "tested"]));
    successful(repvix(
        fresh.path(),
        &["clone", "--group", "fleet", "--recover"],
    ));
    let api = fresh.path().join("repos/api");
    assert_eq!(git(&api, &["rev-parse", "HEAD"]), oid);
    assert_eq!(git(&api, &["branch", "--show-current"]), "");
    assert_eq!(
        fs::read_to_string(api.join("tracked.txt")).unwrap(),
        "main\n"
    );
    assert_eq!(git(&api, &["status", "--porcelain"]), "");
    assert!(
        !repvix(fresh.path(), &["clone", "--group", "fleet", "--recover"])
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
        &[
            "add",
            "--group",
            "fleet",
            child.to_str().unwrap(),
            "--path",
            "parent",
        ],
    ));
    assert!(
        !repvix(root, &["clone", "--group", "fleet", "--recover"])
            .status
            .success()
    );
    assert_eq!(fs::read_dir(root.join("repos")).unwrap().count(), 0);
    assert_eq!(
        fs::read_to_string(parent.join("child")).unwrap(),
        "occupied"
    );
    successful(repvix(root, &["remove", "child"]));
    successful(repvix(root, &["clone", "--group", "fleet", "--recover"]));
}

#[test]
fn concurrent_registration_preserves_each_update_and_initialization_can_be_retried() {
    let d = tempdir().unwrap();
    let root = d.path();
    fs::create_dir(root.join(".gitignore")).unwrap();
    assert!(!repvix(root, &["init"]).status.success());
    assert!(!root.join(".repvix/manifests/default.yaml").exists());
    assert!(!root.join(".repvix/state.yaml").exists());
    fs::remove_dir(root.join(".gitignore")).unwrap();
    fs::write(root.join(".gitignore"), "*.cache").unwrap();
    init(root);
    let ignore = fs::read_to_string(root.join(".gitignore")).unwrap();
    assert!(
        ignore.contains("*.cache\n")
            && ignore.lines().any(|line| line == "/.repvix/state.yaml")
            && !ignore.lines().any(|line| line == "/.repvix/")
            && ignore.contains("/repos/")
    );
    std::thread::scope(|scope| {
        for n in 0..8 {
            scope.spawn(move || {
                successful(repvix(
                    root,
                    &[
                        "add",
                        "--group",
                        "fleet",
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
    successful(repvix(root, &["clone", "--group", "fleet"]));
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
    assert!(
        !repvix(root, &["clone", "--group", "fleet"])
            .status
            .success()
    );
    assert!(!root.join("repos/b").exists());

    manifest.strict = false;
    manifest.save(root, "default", false).unwrap();
    let cloned = repvix(root, &["clone", "--group", "fleet"]);
    assert!(String::from_utf8_lossy(&cloned.stderr).contains("a: origin mismatch"));
    assert!(successful(cloned).contains("1 ready, 1 skipped"));
    assert!(root.join("repos/b/.git").exists());
    assert!(
        !repvix(root, &["manifest", "export", "incomplete", "--pin"])
            .status
            .success()
    );
    assert!(!root.join(".repvix/manifests/incomplete.yaml").exists());
}

#[test]
fn group_selection_requires_a_name_and_leaves_no_partial_changes_on_cancel() {
    let d = tempdir().unwrap();
    let root = d.path();
    init(root);
    register(root, "api");
    let path = root.join(".repvix/manifests/default.yaml");
    let before = fs::read(&path).unwrap();
    for args in [
        vec!["add", "https://example.org/web.git", "--branch", "main"],
        vec!["import", "--regex", ".*"],
        vec!["clone"],
        vec!["sync"],
    ] {
        let failed = repvix(root, &args);
        assert!(!failed.status.success());
        assert!(String::from_utf8_lossy(&failed.stderr).contains("--group"));
        let canceled = terminal(root, &args, "\u{4}");
        assert!(!canceled.status.success());
        assert!(String::from_utf8_lossy(&canceled.stderr).contains("input ended"));
    }
    for command in ["clone", "sync"] {
        let failed = repvix(root, &[command, "--group", "typo"]);
        assert!(!failed.status.success());
        assert!(String::from_utf8_lossy(&failed.stderr).contains("unknown group"));
    }
    assert!(!root.join("repos/api").exists());
    assert_eq!(fs::read(path).unwrap(), before);
}

#[test]
fn clone_recovery_and_sync_only_target_the_selected_group() {
    let d = tempdir().unwrap();
    let root = d.path();
    init(root);
    let api_remote = register(root, "api");
    let tools_remote = create_repository(&root.join("sources"), "tools", "develop");
    let added = terminal(
        root,
        &["add", tools_remote.to_str().unwrap()],
        "BAD\ntools\n",
    );
    assert!(String::from_utf8_lossy(&added.stderr).contains("invalid group name"));
    successful(added);
    let mut manifest = Manifest::load(root, "default").unwrap();
    manifest.strict = true;
    manifest.save(root, "default", false).unwrap();

    let api = root.join("repos/api");
    let tools = root.join("repos/tools");
    let cloned = terminal(root, &["clone", "--recover"], "typo\nfleet\n");
    let prompts = String::from_utf8_lossy(&cloned.stderr);
    assert!(
        prompts.contains("Available groups: fleet, tools") && prompts.contains("unknown group")
    );
    successful(cloned);
    assert!(!tools.exists());
    successful(repvix(root, &["sync", "--group", "fleet"]));
    successful(repvix(root, &["clone", "--group", "tools", "--recover"]));

    let previous = git(&tools, &["rev-parse", "HEAD"]);
    let previous_remote = git(&tools, &["rev-parse", "origin/main"]);
    for remote in [&api_remote, &tools_remote] {
        fs::write(remote.join("tracked.txt"), "new revision\n").unwrap();
        commit(remote);
    }
    fs::write(tools.join("tracked.txt"), "local changes\n").unwrap();
    git(&tools, &["remote", "set-url", "origin", "invalid"]);
    successful(terminal(root, &["sync"], "fleet\n"));
    assert_eq!(
        git(&api, &["rev-parse", "HEAD"]),
        git(&api_remote, &["rev-parse", "HEAD"])
    );
    assert_eq!(git(&tools, &["rev-parse", "HEAD"]), previous);
    assert_eq!(git(&tools, &["rev-parse", "origin/main"]), previous_remote);
    assert_eq!(
        fs::read_to_string(tools.join("tracked.txt")).unwrap(),
        "local changes\n"
    );
    for command in ["list", "status"] {
        let output = successful(repvix(root, &[command]));
        assert!(output.contains("GROUP"));
        assert!(
            output
                .lines()
                .any(|l| l.split_whitespace().take(2).eq(["api", "fleet"]))
        );
        assert!(
            output
                .lines()
                .any(|l| l.split_whitespace().take(2).eq(["tools", "tools"]))
        );
    }
}

#[test]
fn exports_preserve_all_groups_and_bulk_import_can_regroup_pinned_repositories() {
    let d = tempdir().unwrap();
    let root = d.path();
    init(root);
    for (name, group) in [("cart", "robot"), ("camera", "vision")] {
        let source = create_repository(&root.join("sources"), name, "develop");
        successful(repvix(
            root,
            &["add", source.to_str().unwrap(), "--group", group],
        ));
        successful(repvix(root, &["clone", "--group", group]));
    }
    for (name, flag) in [("qa", "--pin"), ("copy", "--copy")] {
        successful(repvix(root, &["manifest", "export", name, flag]));
        let saved = Manifest::load(root, name).unwrap();
        assert!(
            saved
                .repos
                .iter()
                .map(|r| r.group.as_str())
                .eq(["robot", "vision"])
        );
        for repo in saved.repos {
            let expected = if flag == "--copy" {
                "HEAD".into()
            } else {
                git(
                    &root.join("repos").join(repo.destination),
                    &["rev-parse", "HEAD"],
                )
            };
            assert_eq!(repo.revision.commit, expected);
        }
    }
    successful(repvix(root, &["manifest", "checkout", "qa"]));
    let original = Manifest::load(root, "qa").unwrap();
    let imported = terminal(root, &["import", "--regex", "^ca"], "hardware\n");
    assert_eq!(
        String::from_utf8_lossy(&imported.stderr)
            .matches("Group name")
            .count(),
        1
    );
    successful(imported);
    let updated = Manifest::load(root, "qa").unwrap();
    for (before, after) in original.repos.iter().zip(&updated.repos) {
        assert_eq!(after.group, "hardware");
        assert_eq!(before.revision.commit, after.revision.commit);
    }
    assert_eq!(updated.repos.len(), 2);
    assert!(
        !repvix(root, &["clone", "--group", "robot"])
            .status
            .success()
    );
    assert_eq!(
        Manifest::load(root, "default").unwrap().repos[0].group,
        "robot"
    );
}

#[test]
fn nested_v2_selection_does_not_shadow_shared_hidden_manifests() {
    let d = tempdir().unwrap();
    let root = d.path();
    successful(repvix(root, &["init"]));
    register(root, "cart");
    git(root, &["init", "--quiet"]);
    assert_eq!(
        git(root, &["check-ignore", ".repvix/state.yaml"]),
        ".repvix/state.yaml"
    );
    assert_eq!(
        git(
            root,
            &[
                "ls-files",
                "--others",
                "--exclude-standard",
                "--",
                ".repvix"
            ]
        ),
        ".repvix/manifests/default.yaml"
    );
    let child = root.join("tools");
    fs::create_dir_all(child.join(".repvix")).unwrap();
    fs::create_dir(child.join("manifests")).unwrap();
    fs::write(
        child.join(".repvix/state.yaml"),
        "version: 1\nactive_manifest: local\n",
    )
    .unwrap();
    fs::write(child.join("manifests/local.yaml"), "version: 1\n").unwrap();
    assert_eq!(
        successful(repvix(&child, &["manifest", "list"])).trim(),
        "* default"
    );
    assert!(successful(repvix(&child, &["list"])).contains("cart"));
}
