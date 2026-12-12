//! Undo points (Pro): a snapshot of a git repository's files before an agent works on it, and a
//! rollback that puts the files back. Snapshots are commits under `refs/acc/undo/`, made with a
//! private index, so the user's index, branches, HEAD and stash are never touched. Untracked
//! files are included (ignored ones are not). A rollback first takes a snapshot of its own, so it
//! can be undone too.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Undo points kept per repository; older ones are dropped.
pub const KEEP: usize = 50;
const REFS: &str = "refs/acc/undo";

#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub sha: String,
    pub ts: u64,
    pub label: String,
}

/// "2026-12-12 05:40": a point's local time, for lists.
pub fn when(ts: u64, offset: i64) -> String {
    let t = crate::audit::iso((ts as i64 + offset).max(0) as u64);
    t.get(..16).unwrap_or(&t).replace('T', " ")
}

fn git(dir: &Path, args: &[&str], index: Option<&Path>) -> Result<String, String> {
    let mut c = Command::new("git");
    c.arg("-C").arg(dir).args(args).stdin(Stdio::null());
    // a fixed identity: commit-tree fails where the user has none, and these aren't theirs
    for (k, v) in [
        ("GIT_AUTHOR_NAME", "Agent Control Centre"),
        ("GIT_AUTHOR_EMAIL", "acc@localhost"),
        ("GIT_COMMITTER_NAME", "Agent Control Centre"),
        ("GIT_COMMITTER_EMAIL", "acc@localhost"),
    ] {
        c.env(k, v);
    }
    if let Some(i) = index {
        c.env("GIT_INDEX_FILE", i);
    }
    let o = c.output().map_err(|e| format!("git: {e}"))?;
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).trim_end().to_string())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
    }
}

/// The top folder of the repository `dir` is in, if it is in one.
pub fn root(dir: &Path) -> Option<PathBuf> {
    git(dir, &["rev-parse", "--show-toplevel"], None)
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

/// A tree of the working folder as it is now (tracked and untracked, not ignored).
fn current_tree(root: &Path) -> Result<String, String> {
    let gitdir = PathBuf::from(git(root, &["rev-parse", "--absolute-git-dir"], None)?);
    let tmp = gitdir.join(format!("acc-undo-index-{}", std::process::id()));
    // start from the real index so only changed files are hashed again
    if std::fs::copy(gitdir.join("index"), &tmp).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    let tree = git(root, &["add", "-A", "--", "."], Some(&tmp))
        .and_then(|_| git(root, &["write-tree"], Some(&tmp)));
    let _ = std::fs::remove_file(&tmp);
    tree
}

/// Undo points of the repository `dir` is in, newest first.
pub fn list(dir: &Path) -> Vec<Point> {
    let Ok(out) = git(
        dir,
        &[
            "for-each-ref",
            "--format=%(refname)%09%(objectname)%09%(contents:subject)",
            REFS,
        ],
        None,
    ) else {
        return vec![];
    };
    let mut v: Vec<Point> = out
        .lines()
        .filter_map(|l| {
            let mut p = l.splitn(3, '\t');
            let (name, sha, subject) = (p.next()?, p.next()?, p.next().unwrap_or(""));
            let ts = name.rsplit('/').next()?.split('-').next()?.parse().ok()?;
            Some(Point {
                sha: sha.into(),
                ts,
                label: subject.trim_start_matches("acc undo: ").into(),
            })
        })
        .collect();
    v.sort_by(|a, b| b.ts.cmp(&a.ts).then(b.sha.cmp(&a.sha)));
    v
}

/// Take an undo point of the repository `dir` is in. None when `dir` isn't in a repository or
/// nothing changed since the newest point.
pub fn snapshot(dir: &Path, label: &str) -> Result<Option<Point>, String> {
    let Some(root) = root(dir) else {
        return Ok(None);
    };
    let tree = current_tree(&root)?;
    let points = list(&root);
    if let Some(last) = points.first()
        && git(
            &root,
            &["rev-parse", &format!("{}^{{tree}}", last.sha)],
            None,
        )
        .ok()
            == Some(tree.clone())
    {
        return Ok(None);
    }
    let label: String = label.split_whitespace().collect::<Vec<_>>().join(" ");
    let label: String = label.chars().take(120).collect();
    let msg = format!("acc undo: {label}");
    let head = git(&root, &["rev-parse", "--verify", "-q", "HEAD"], None).ok();
    let mut args = vec!["commit-tree", tree.as_str(), "-m", msg.as_str()];
    if let Some(h) = head.as_deref() {
        args.extend(["-p", h]);
    }
    let sha = git(&root, &args, None)?;
    let ts = crate::store::now_secs();
    let name = format!("{REFS}/{ts}-{}", &sha[..12.min(sha.len())]);
    git(&root, &["update-ref", &name, &sha], None)?;
    for old in points.iter().skip(KEEP - 1) {
        let _ = git(
            &root,
            &[
                "update-ref",
                "-d",
                &format!("{REFS}/{}-{}", old.ts, &old.sha[..12.min(old.sha.len())]),
            ],
            None,
        );
    }
    Ok(Some(Point { sha, ts, label }))
}

/// Files that differ now from an undo point: (A added since, M changed, D deleted since, path).
pub fn changes(dir: &Path, sha: &str) -> Result<Vec<(char, String)>, String> {
    let root = root(dir).ok_or("not a git repository")?;
    let now = current_tree(&root)?;
    let out = git(
        &root,
        &["diff", "--no-renames", "--name-status", "-z", sha, &now],
        None,
    )?;
    // -z: "M\0path\0A\0path\0", so names with spaces or odd characters come through as they are
    let parts: Vec<&str> = out.split('\0').filter(|p| !p.is_empty()).collect();
    Ok(parts
        .chunks(2)
        .filter_map(|c| Some((c.first()?.chars().next()?, c.get(1)?.to_string())))
        .collect())
}

/// Put the files back as they were at an undo point. Files added since are deleted, changed
/// and deleted ones restored. HEAD, branches and the index stay as they are. Takes an undo
/// point first, so this can be undone. Returns how many files changed.
pub fn rollback(dir: &Path, sha: &str) -> Result<usize, String> {
    let root = root(dir).ok_or("not a git repository")?;
    if !list(&root).iter().any(|p| p.sha == sha) {
        return Err("that undo point isn't in this repository".into());
    }
    let changed = changes(&root, sha)?;
    if changed.is_empty() {
        return Ok(0);
    }
    snapshot(&root, "before rolling back")?;
    for (st, path) in &changed {
        if *st == 'A' {
            let p = root.join(path);
            if !path.split(['/', '\\']).any(|c| c == "..") && p.starts_with(&root) {
                let _ = std::fs::remove_file(p);
            }
        }
    }
    if changed.iter().any(|(st, _)| *st != 'A') {
        git(
            &root,
            &["restore", "--source", sha, "--worktree", "--", "."],
            None,
        )?;
    }
    Ok(changed.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("acc-undo-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        git(&d, &["init", "-q"], None).unwrap();
        git(&d, &["config", "core.autocrlf", "false"], None).unwrap();
        std::fs::write(d.join("a.txt"), "one\n").unwrap();
        std::fs::write(d.join(".gitignore"), "target/\n").unwrap();
        git(&d, &["add", "-A"], None).unwrap();
        git(&d, &["commit", "-qm", "first"], None).unwrap();
        d
    }

    #[test]
    fn snapshot_and_roll_back_without_touching_the_index_or_head() {
        let d = repo("roll");
        let head = git(&d, &["rev-parse", "HEAD"], None).unwrap();
        std::fs::write(d.join("draft.txt"), "untracked work\n").unwrap();
        let p = snapshot(&d, "before the agent").unwrap().unwrap();
        assert_eq!(p.label, "before the agent");
        assert!(snapshot(&d, "again").unwrap().is_none()); // nothing changed
        // the agent's work
        std::fs::write(d.join("a.txt"), "changed\n").unwrap();
        std::fs::remove_file(d.join("draft.txt")).unwrap();
        std::fs::write(d.join("new file.txt"), "made by the agent\n").unwrap();
        std::fs::create_dir_all(d.join("target")).unwrap();
        std::fs::write(d.join("target/out"), "ignored\n").unwrap();
        let mut c = changes(&d, &p.sha).unwrap();
        c.sort();
        assert_eq!(
            c,
            vec![
                ('A', "new file.txt".into()),
                ('D', "draft.txt".into()),
                ('M', "a.txt".into())
            ]
        );
        assert_eq!(rollback(&d, &p.sha).unwrap(), 3);
        assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "one\n");
        assert_eq!(
            std::fs::read_to_string(d.join("draft.txt")).unwrap(),
            "untracked work\n"
        );
        assert!(!d.join("new file.txt").exists());
        assert!(d.join("target/out").exists()); // ignored files are left alone
        assert_eq!(git(&d, &["rev-parse", "HEAD"], None).unwrap(), head);
        assert_eq!(
            git(&d, &["status", "--porcelain"], None).unwrap(),
            "?? draft.txt"
        );
        // the rollback took its own undo point, with the agent's work in it
        let pts = list(&d);
        assert_eq!(pts.len(), 2);
        assert!(pts.iter().any(|x| x.label == "before rolling back"));
        assert!(rollback(&d, "0123456789abcdef").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn outside_a_repository_nothing_happens() {
        let d = std::env::temp_dir().join(format!("acc-undo-none-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        if root(&d).is_none() {
            assert!(snapshot(&d, "x").unwrap().is_none());
            assert!(list(&d).is_empty());
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
