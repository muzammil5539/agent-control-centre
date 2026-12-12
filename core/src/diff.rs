//! Diff in the approval (Pro): before you approve a file edit, see the lines it changes.
//! A small line diff (longest common subsequence after trimming the common start and end),
//! enough for the edits coding agents make; very large inputs fall back to "all old, all new".
use serde_json::Value;
use std::path::Path;

/// Most lines shown in one approval; the rest is counted.
pub const MAX_LINES: usize = 200;
const CONTEXT: usize = 3;
const MAX_CELLS: usize = 4_000_000; // LCS table size limit (old lines x new lines)
const MAX_FILE: u64 = 512 * 1024; // a bigger file being overwritten is summarised, not read

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Op {
    Same,
    Del,
    Add,
}

/// Line by line: what stays, what goes, what comes in, in order.
pub fn lines<'a>(old: &'a str, new: &'a str) -> Vec<(Op, &'a str)> {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    let pre = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let suf = a[pre..]
        .iter()
        .rev()
        .zip(b[pre..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (ma, mb) = (&a[pre..a.len() - suf], &b[pre..b.len() - suf]);
    let mut out: Vec<(Op, &str)> = a[..pre].iter().map(|l| (Op::Same, *l)).collect();
    if ma.len().saturating_mul(mb.len()) > MAX_CELLS {
        out.extend(ma.iter().map(|l| (Op::Del, *l)));
        out.extend(mb.iter().map(|l| (Op::Add, *l)));
    } else {
        // lcs[i][j] = longest common subsequence of ma[i..] and mb[j..]
        let (n, m) = (ma.len(), mb.len());
        let mut lcs = vec![0u32; (n + 1) * (m + 1)];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                lcs[i * (m + 1) + j] = if ma[i] == mb[j] {
                    lcs[(i + 1) * (m + 1) + j + 1] + 1
                } else {
                    lcs[(i + 1) * (m + 1) + j].max(lcs[i * (m + 1) + j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < n || j < m {
            if i < n && j < m && ma[i] == mb[j] {
                out.push((Op::Same, ma[i]));
                i += 1;
                j += 1;
            } else if j < m && (i == n || lcs[(i + 1) * (m + 1) + j] < lcs[i * (m + 1) + j + 1]) {
                out.push((Op::Add, mb[j]));
                j += 1;
            } else {
                out.push((Op::Del, ma[i]));
                i += 1;
            }
        }
    }
    out.extend(a[a.len() - suf..].iter().map(|l| (Op::Same, *l)));
    out
}

/// Changed lines with a few lines of context, as text: "+ " added, "- " removed, "  " kept,
/// "…" for skipped unchanged lines. At most `MAX_LINES` lines.
pub fn unified(old: &str, new: &str) -> String {
    let all = lines(old, new);
    let near: Vec<bool> = (0..all.len())
        .map(|k| {
            let lo = k.saturating_sub(CONTEXT);
            let hi = (k + CONTEXT + 1).min(all.len());
            all[lo..hi].iter().any(|(op, _)| *op != Op::Same)
        })
        .collect();
    let mut out: Vec<String> = vec![];
    let mut skipped = false;
    for (k, (op, l)) in all.iter().enumerate() {
        if !near[k] {
            skipped = true;
            continue;
        }
        if skipped && !out.is_empty() {
            out.push("…".into());
        }
        skipped = false;
        let mark = match op {
            Op::Same => ' ',
            Op::Del => '-',
            Op::Add => '+',
        };
        out.push(format!(
            "{mark} {}",
            l.chars().take(300).collect::<String>()
        ));
    }
    if out.len() > MAX_LINES {
        let more = out.len() - MAX_LINES;
        out.truncate(MAX_LINES);
        out.push(format!("… {more} more lines"));
    }
    out.join("\n")
}

/// The diff a Claude Code file tool call would make, or None for other tools.
/// `cwd` resolves a relative path for Write, which compares against the file on disk.
pub fn for_tool(v: &Value) -> Option<String> {
    let tool = v.get("tool_name").and_then(Value::as_str)?;
    let input = v.get("tool_input")?;
    let s = |k: &str| input.get(k).and_then(Value::as_str).unwrap_or("");
    let d = match tool {
        "Edit" => edit(s("old_string"), s("new_string"), input),
        "MultiEdit" => input
            .get("edits")?
            .as_array()?
            .iter()
            .map(|e| {
                let g = |k: &str| e.get(k).and_then(Value::as_str).unwrap_or("");
                edit(g("old_string"), g("new_string"), e)
            })
            .collect::<Vec<_>>()
            .join("\n…\n"),
        "Write" => {
            let path = s("file_path");
            let full = if Path::new(path).has_root() {
                Path::new(path).to_path_buf()
            } else {
                Path::new(v.get("cwd").and_then(Value::as_str).unwrap_or(".")).join(path)
            };
            match std::fs::metadata(&full) {
                Ok(m) if m.len() > MAX_FILE => format!(
                    "(replaces a {} KB file; too large to compare)\n{}",
                    m.len() / 1024,
                    unified("", s("content"))
                ),
                Ok(_) => {
                    let old = std::fs::read_to_string(&full).unwrap_or_default();
                    if old == s("content") {
                        "(no change)".into()
                    } else {
                        unified(&old, s("content"))
                    }
                }
                Err(_) => format!("(new file)\n{}", unified("", s("content"))),
            }
        }
        _ => return None,
    };
    Some(d)
}

fn edit(old: &str, new: &str, input: &Value) -> String {
    let d = unified(old, new);
    if input.get("replace_all").and_then(Value::as_bool) == Some(true) {
        format!("(every match in the file)\n{d}")
    } else {
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn line_diffs() {
        let old = "a\nb\nc\nd\n";
        let new = "a\nB\nc\nd\ne\n";
        assert_eq!(
            lines(old, new),
            vec![
                (Op::Same, "a"),
                (Op::Del, "b"),
                (Op::Add, "B"),
                (Op::Same, "c"),
                (Op::Same, "d"),
                (Op::Add, "e")
            ]
        );
        assert_eq!(unified("x", "x"), ""); // nothing changed, nothing shown
        assert_eq!(unified("", "new"), "+ new");
        // far-apart changes keep three lines of context and mark the gap
        let old: String = (1..=20).map(|i| format!("{i}\n")).collect();
        let new = old.replace("2\n", "two\n").replace("19\n", "nineteen\n");
        let u = unified(&old, &new);
        assert!(u.starts_with("  1\n- 2\n+ two\n  3\n  4\n  5\n…\n"));
        assert!(u.ends_with("- 19\n+ nineteen\n  20"));
        // long output is cut and counted
        let big: String = (0..500).map(|i| format!("{i}\n")).collect();
        let u = unified("", &big);
        assert_eq!(u.lines().count(), MAX_LINES + 1);
        assert!(u.ends_with("… 300 more lines"));
    }

    #[test]
    fn claude_file_tools() {
        let edit = json!({"tool_name": "Edit", "tool_input": {"file_path": "/w/a.rs", "old_string": "let x = 1;", "new_string": "let x = 2;"}});
        assert_eq!(for_tool(&edit).unwrap(), "- let x = 1;\n+ let x = 2;");
        let multi = json!({"tool_name": "MultiEdit", "tool_input": {"file_path": "/w/a.rs", "edits": [
            {"old_string": "a", "new_string": "b"}, {"old_string": "c", "new_string": "d", "replace_all": true}]}});
        assert_eq!(
            for_tool(&multi).unwrap(),
            "- a\n+ b\n…\n(every match in the file)\n- c\n+ d"
        );
        let dir = std::env::temp_dir().join(format!("acc-diff-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("f.txt"), "one\ntwo\n").unwrap();
        let write = |name: &str, content: &str| json!({"tool_name": "Write", "cwd": dir, "tool_input": {"file_path": name, "content": content}});
        assert_eq!(
            for_tool(&write("f.txt", "one\n2\n")).unwrap(),
            "  one\n- two\n+ 2"
        );
        assert_eq!(
            for_tool(&write("f.txt", "one\ntwo\n")).unwrap(),
            "(no change)"
        );
        assert_eq!(
            for_tool(&write("new.txt", "hi")).unwrap(),
            "(new file)\n+ hi"
        );
        assert_eq!(
            for_tool(&json!({"tool_name": "Bash", "tool_input": {"command": "ls"}})),
            None
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
