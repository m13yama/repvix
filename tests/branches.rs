mod common;
use common::*;
use repvix::manifest::Manifest;
use std::fs;
use tempfile::tempdir;

#[test]
fn clone_prepares_explicit_and_remote_default_branches() {
    let directory = tempdir().unwrap();
    let root = directory.path();
    successful(repvix(root, &["init"]));
    for (name, branch, flag) in [
        ("api", "release/next", Some("--branch")),
        ("web", "develop", Some("-b")),
        ("worker", "feature/local", None),
    ] {
        let remote = create_repository(&root.join("remotes"), name, branch);
        let mut args = vec!["add", "--group", "fleet", remote.to_str().unwrap()];
        if let Some(flag) = flag {
            args.extend([flag, branch]);
        }
        successful(repvix(root, &args));
    }
    let config = Manifest::load(root, "default").unwrap();
    assert_eq!(config.repos[0].revision.branch.as_str(), "release/next");
    assert_eq!(config.repos[1].revision.branch.as_str(), "develop");
    assert_eq!(config.repos[2].revision.branch, "main");

    successful(repvix(root, &["clone", "--group", "fleet"]));
    for (name, branch) in [
        ("api", "release/next"),
        ("web", "develop"),
        ("worker", "main"),
    ] {
        let repository = root.join(name);
        assert_eq!(git(&repository, &["branch", "--show-current"]), branch);
        assert_eq!(
            fs::read_to_string(repository.join("tracked.txt")).unwrap(),
            format!("{branch}\n")
        );
        assert_eq!(
            git(&repository, &["rev-parse", "--abbrev-ref", "@{upstream}"]),
            format!("origin/{branch}")
        );
    }
    let list = successful(repvix(root, &["list"]));
    assert!(list.lines().next().unwrap().contains("BRANCH"), "{list}");
    assert!(list.contains("release/next"), "{list}");
    assert!(list.contains("develop"), "{list}");

    let worker = root.join("worker");
    git(&worker, &["checkout", "feature/local"]);
    fs::write(worker.join("tracked.txt"), "local edits\n").unwrap();
    assert!(
        !repvix(root, &["clone", "--group", "fleet"])
            .status
            .success()
    );
    assert_eq!(git(&worker, &["branch", "--show-current"]), "feature/local");
    assert_eq!(
        fs::read_to_string(worker.join("tracked.txt")).unwrap(),
        "local edits\n"
    );
}

#[test]
fn clone_switches_existing_branches_without_overwriting_conflicting_changes() {
    let directory = tempdir().unwrap();
    let root = directory.path();
    let api_remote = create_repository(&root.join("remotes"), "api", "release/next");
    successful(repvix(root, &["init"]));
    successful(repvix(
        root,
        &["add", "--group", "fleet", api_remote.to_str().unwrap()],
    ));
    successful(repvix(root, &["clone", "--group", "fleet"]));

    let mut config = Manifest::load(root, "default").unwrap();
    config.repos[0].revision.branch = "release/next".into();
    config.save(root, "default", false).unwrap();
    let api = root.join("api");
    fs::write(api.join("tracked.txt"), "local edits\n").unwrap();

    let web_remote = create_repository(&root.join("remotes"), "web", "develop");
    successful(repvix(
        root,
        &[
            "add",
            "--group",
            "fleet",
            web_remote.to_str().unwrap(),
            "--branch",
            "develop",
        ],
    ));
    let failed = repvix(root, &["clone", "--group", "fleet"]);
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains("one or more repositories failed"));
    assert_eq!(git(&api, &["branch", "--show-current"]), "main");
    assert_eq!(
        fs::read_to_string(api.join("tracked.txt")).unwrap(),
        "local edits\n"
    );
    assert_eq!(
        git(&root.join("web"), &["branch", "--show-current"]),
        "develop"
    );

    fs::write(api.join("tracked.txt"), "main\n").unwrap();
    fs::write(api.join("notes.txt"), "keep this untracked file\n").unwrap();
    successful(repvix(root, &["clone", "--group", "fleet"]));
    assert_eq!(git(&api, &["branch", "--show-current"]), "release/next");
    assert_eq!(
        git(&api, &["rev-parse", "--abbrev-ref", "@{upstream}"]),
        "origin/release/next"
    );
    assert_eq!(
        fs::read_to_string(api.join("notes.txt")).unwrap(),
        "keep this untracked file\n"
    );
}

#[test]
fn clone_reports_missing_branches_and_continues_with_other_repositories() {
    let directory = tempdir().unwrap();
    let root = directory.path();
    successful(repvix(root, &["init"]));
    for (name, branch) in [("api", "missing"), ("web", "develop")] {
        let remote = create_repository(&root.join("remotes"), name, "develop");
        successful(repvix(
            root,
            &[
                "add",
                "--group",
                "fleet",
                remote.to_str().unwrap(),
                "--branch",
                branch,
            ],
        ));
    }

    let failed = repvix(root, &["clone", "--group", "fleet"]);
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains("one or more repositories failed"));
    assert!(String::from_utf8_lossy(&failed.stderr).contains("missing"));
    assert!(!root.join("api/.git").exists());
    assert_eq!(
        git(&root.join("web"), &["branch", "--show-current"]),
        "develop"
    );
}

#[test]
fn import_records_current_branches_and_allows_explicit_overrides() {
    let directory = tempdir().unwrap();
    let root = directory.path();
    let src = root.join("src");
    for (name, branch) in [("api", "release/next"), ("web", "develop")] {
        let repository = create_repository(&src, name, branch);
        git(
            &repository,
            &[
                "remote",
                "add",
                "origin",
                &format!("https://example.com/{name}.git"),
            ],
        );
        git(&repository, &["checkout", branch]);
    }
    successful(repvix(root, &["init"]));
    successful(repvix(root, &["import", "--group", "fleet", "src/api"]));
    let config = Manifest::load(root, "default").unwrap();
    assert_eq!(config.workspace.base_path, ".");
    assert_eq!(config.repos[0].destination, "src/api");
    assert_eq!(config.repos[0].revision.branch, "release/next");

    successful(repvix(
        root,
        &["import", "--group", "fleet", "--regex", ".*"],
    ));
    let config = Manifest::load(root, "default").unwrap();
    assert_eq!(config.repos[1].destination, "src/web");
    assert_eq!(config.repos[0].revision.branch.as_str(), "release/next");
    assert_eq!(config.repos[1].revision.branch.as_str(), "develop");

    let api = src.join("api");
    git(&api, &["checkout", "main"]);
    successful(repvix(&src, &["import", "--group", "fleet", "api"]));
    assert_eq!(
        Manifest::load(root, "default").unwrap().repos[0]
            .revision
            .branch
            .as_str(),
        "main"
    );

    successful(repvix(
        root,
        &[
            "import",
            "--group",
            "fleet",
            "src/api",
            "src/web",
            "--branch",
            "feature/shared",
        ],
    ));
    let config = Manifest::load(root, "default").unwrap();
    assert!(
        config
            .repos
            .iter()
            .all(|repo| repo.revision.branch.as_str() == "feature/shared")
    );
    assert_eq!(git(&api, &["branch", "--show-current"]), "main");
    assert_eq!(
        git(&src.join("web"), &["branch", "--show-current"]),
        "develop"
    );

    successful(repvix(
        root,
        &["import", "--group", "fleet", "--regex", ".*", "-b", "main"],
    ));
    assert!(
        Manifest::load(root, "default")
            .unwrap()
            .repos
            .iter()
            .all(|repo| repo.revision.branch.as_str() == "main")
    );
}

#[test]
fn detached_import_requires_a_branch_without_changing_head_or_configuration() {
    let directory = tempdir().unwrap();
    let root = directory.path();
    successful(repvix(root, &["init"]));
    let api = create_repository(&root.join("repos"), "api", "release/next");
    git(
        &api,
        &["remote", "add", "origin", "https://example.com/api.git"],
    );
    git(&api, &["checkout", "--detach"]);
    let before = fs::read(root.join(".repvix/manifests/default.yaml")).unwrap();

    let failed = repvix(root, &["import", "--group", "fleet", "repos/api"]);
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains("detached HEAD"));
    assert_eq!(
        fs::read(root.join(".repvix/manifests/default.yaml")).unwrap(),
        before
    );

    successful(repvix(
        root,
        &[
            "import",
            "--group",
            "fleet",
            "repos/api",
            "-b",
            "release/next",
        ],
    ));
    assert_eq!(
        Manifest::load(root, "default").unwrap().repos[0]
            .revision
            .branch
            .as_str(),
        "release/next"
    );
    assert_eq!(git(&api, &["branch", "--show-current"]), "");
}

#[test]
fn invalid_branches_do_not_change_configuration() {
    let directory = tempdir().unwrap();
    let root = directory.path();
    successful(repvix(root, &["init"]));
    let before = fs::read(root.join(".repvix/manifests/default.yaml")).unwrap();
    for branch in [
        "", " ", "-bad", "HEAD", "bad name", "a..b", "a@{b}", "/main", "main/", "a//b", "a.lock",
        ".hidden", "a.", "a:b",
    ] {
        let failed = repvix(
            root,
            &[
                "add",
                "--group",
                "fleet",
                "https://example.com/api.git",
                &format!("--branch={branch}"),
            ],
        );
        assert!(!failed.status.success(), "accepted {branch:?}");
        assert!(String::from_utf8_lossy(&failed.stderr).contains("invalid repository branch"));
        assert_eq!(
            fs::read(root.join(".repvix/manifests/default.yaml")).unwrap(),
            before
        );
    }
}
