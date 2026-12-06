use std::io::Write;
use std::process::{Command, Output, Stdio};

fn scan(input: &str, args: &[&str]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_release-arcana"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn flags_an_added_multiline_drop_with_file_and_line() {
    let diff = "diff --git a/db/007.sql b/db/007.sql\n--- a/db/007.sql\n+++ b/db/007.sql\n@@ -8,2 +8,4 @@\n ALTER TABLE accounts\n+  DROP\n+  COLUMN nickname\n ;\n";
    let result = scan(diff, &["--ci", "pass", "--fail-on-risk"]);
    let out = String::from_utf8(result.stdout).unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert!(out.contains("Tower of Migrations"));
    assert!(out.contains("db/007.sql:9: DROP COLUMN"));
    assert!(out.contains("CI passed"));
    assert!(out.contains("rollback"));
}

#[test]
fn ignores_removed_ddl_and_sql_inside_comments_and_strings() {
    let diff = r#"diff --git a/db/007.sql b/db/007.sql
--- a/db/007.sql
+++ b/db/007.sql
@@ -1 +1,4 @@
-DROP TABLE obsolete;
+-- ALTER TABLE accounts DROP COLUMN nickname;
+SELECT 'TRUNCATE TABLE accounts';
+DO $$ BEGIN RAISE NOTICE 'DROP TABLE accounts'; END $$;
+ALTER TABLE accounts ADD COLUMN nickname text;
"#;
    let result = scan(diff, &["--fail-on-risk"]);
    let out = String::from_utf8(result.stdout).unwrap();
    assert_eq!(result.status.code(), Some(0));
    assert!(out.contains("No matching migration risks"));
}

#[test]
fn scans_raw_sql_and_continues_reporting_without_a_gate() {
    let sql = "TRUNCATE TABLE audit;\nALTER TABLE users RENAME COLUMN login TO username;\n";
    let result = scan(sql, &[]);
    let out = String::from_utf8(result.stdout).unwrap();
    assert_eq!(result.status.code(), Some(0));
    assert!(out.contains("line 1: TRUNCATE"));
    assert!(out.contains("line 2: RENAME COLUMN"));
}
