---
name: standard-sync
description: Trigger the standard sync workflow and report its result.
when_to_use: Use when the developer asks to sync the shared standard or to check for standard updates.
license: MIT
compatibility: Requires the GitHub CLI (gh), authenticated, and the sync workflow installed.
metadata:
  author: Ailura
---

# Sync the standard

Trigger `standard-sync.yml` with `gh`, wait for the run, and report the result.

## 1. Record the current pull request

Run `gh pr list --head standards/sync --state open --json number,url,updatedAt` and keep
the output to compare later.

## 2. Trigger and wait

Record the time, dispatch, and find the run this dispatch created:

```sh
since=$(date -u +%Y-%m-%dT%H:%M:%SZ)
gh workflow run standard-sync.yml
gh run list --workflow standard-sync.yml --event workflow_dispatch --limit 5 \
  --json databaseId,createdAt \
  --jq ".[] | select(.createdAt >= \"$since\") | .databaseId" | head -1
```

Never pre-check `gh` or its authentication: if a command fails, report the error and
stop, as when the workflow is missing. Do not take the newest run blindly: the dispatch
is asynchronous and may not appear yet; if the list is empty, wait and list again.

Then wait with `gh run watch <databaseId> --exit-status`. On failure, run
`gh run view <databaseId> --log-failed` and report it.

## 3. Report

Repeat step 1.

- New pull request, or one whose `updatedAt` changed: give the developer its title and URL.
- No pull request, or the same one unchanged: say there is nothing to update.

## Do not

Merge, edit, close, comment on or push to the generated pull request or the
`standards/sync` branch. Read it only.
