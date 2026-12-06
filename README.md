# Release Arcana Action

A Rust-powered tarot reading for production releases. Release Arcana reads the SQL diff between two commits and writes three cards to the GitHub Actions job summary: **The Build**, **The Migration**, and **Wheel of Rollback**. A matching SQL operation draws the **Tower of Migrations** and lists its file and line.

## Try it on a pull request

This workflow compares the pull request's base and head. For a production reading, use the currently deployed commit as `base` and the candidate commit as `head`. Both commits must be in the checkout. If the reading follows a build job, pass its status explicitly.

```yaml
name: Release reading
on: pull_request
permissions:
  contents: read
jobs:
  reading:
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/checkout@d23441a48e516b6c34aea4fa41551a30e30af803 # v6
        with:
          fetch-depth: 0
          persist-credentials: false
          ref: ${{ github.event.pull_request.head.sha }}
      - uses: zulyupa-tech-crew/release-arcana-action@v1
        with:
          base: ${{ github.event.pull_request.base.sha }}
          head: ${{ github.event.pull_request.head.sha }}
```

After the job runs, open its **Summary**. The Action posts a warning when it finds a risk and succeeds by default. Set `fail-on-risk: 'true'` if you want a matching rule or failed CI to fail the step after it writes the report.

## Inputs and output

| Input | Default | Description |
| --- | --- | --- |
| `base` | Required | Baseline revision, usually the currently deployed commit. |
| `head` | `HEAD` | Candidate revision. |
| `ci-status` | `unknown` | Supply `pass`, `fail`, or `unknown` based on your workflow's checks. |
| `fail-on-risk` | `false` | Fail the step on a finding or a supplied `fail` status. |

The `risk-detected` output is a string, `true` or `false`. A bad ref or an unreadable diff is a configuration error and fails the Action. The Action needs Git, Bash, and a Rust toolchain with Cargo. It builds the bundled CLI offline and needs no repository write permission or API token of its own.

The scanner flags explicit `DROP TABLE`, `TRUNCATE`, `ALTER TABLE … DROP COLUMN`, and `ALTER TABLE … RENAME COLUMN` in added SQL. It is a rule-based review aid. Verify production compatibility and rollback separately.

[Try Release Arcana in your browser](https://release-arcana-rust.rodosskiand.workers.dev/#migration).
