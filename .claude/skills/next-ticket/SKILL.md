---
name: next-ticket
description: Take one ticket from the ready-for-agent queue to an open pull request with green CI. Use when asked to work the next ticket, a given ticket number, or the agent factory queue.
---

# Next ticket

One run delivers one thing: a pull request with green CI, or a ticket handed back with the reason. Read `docs/agents/factory.md` first; it defines the labels, **trusted** text and the **verdict**.

## 1. Choose the work

Take the first that applies:

1. **A number was given.** A ticket is new work, an `agent` pull request is rework. End the run and say why when the ticket has an active claim or an open pull request from this repo, or when the pull request comes from a fork, whose code must not run here.
2. **Rework.** The oldest open `agent` pull request without `ready-for-human`, from this repo rather than a fork, whose ticket has no active claim, where at least one holds: the verdict for the current head is `changes`, CI is red, it conflicts with `main`, or it is a draft (the owner has let a stopped one go on).
3. **Two or more open `agent` pull requests without `ready-for-human`.** End the run and say so: the owner's reading time is the bottleneck.
4. **New work.** The oldest ticket from the first list that is absent from the second, is not reserved for the owner, and has no open blockers and no active claim:

   ```bash
   gh issue list --search 'is:open label:ready-for-agent sort:created-asc' --json number,title,labels,assignees
   # tickets that already have an open pull request; forks do not count, or a stranger could hide a ticket
   gh pr list --state open --limit 100 --json isCrossRepository,closingIssuesReferences \
     --jq '[.[] | select(.isCrossRepository | not) | .closingIssuesReferences[].number]'
   gh api 'repos/{owner}/{repo}/issues/<n>' --jq .issue_dependencies_summary.blocked_by
   ```

   Outside macOS (`uname` is not `Darwin`) also skip tickets labelled `mac`.

Claim the ticket before any other work, and assign new work to `@me`.

**Done when** exactly one ticket carries your uncontested claim, or the run has ended with the reason stated.

For rework, check out the branch, merge `main` in when it conflicts, and take as requirements the blocking findings of the verdict and the owner's later comments. Then continue from step 4.

## 2. Understand it

Read the ticket with its comments, `docs/SPEC.md`, `docs/DECISIONS.md` and the code involved. Write down for each acceptance criterion how it will be proved: an automated test, a command, or a check only a person can make (pen, tablet, look on a real screen).

**Done when** every criterion has a proof planned. If one is ambiguous, contradicts a decision, or cannot be met, the ticket is stuck. If this is not macOS and the ticket turns out to need code that runs only there, add the label `mac`, remove the assignee, release the claim and choose again.

## 3. Go red

Branch from fresh `origin/main` as `agent/<n>-<slug>`, unless the session was given a branch to use. When a dead run left that branch behind, continue from it. On the owner's own computer work in a separate git worktree, so their checkout stays as it was.

Write the test first and watch it go **red**: it compiles, runs, and fails for the reason the ticket describes. When the behaviour sits in the window code, first move the existing decision into a plain function, unchanged and in its own commit, and test that function. A refactoring ticket has no red test; its proof is that the existing tests pass with their expectations untouched.

**Done when** the red output is saved for the pull request, or the ticket is a refactoring.

## 4. Go green

Make the smallest change that meets the criteria. Something else worth fixing goes in the pull request body as a remark, and stays out of the diff. When behaviour described in `docs/SPEC.md` changes, change the document in the same pull request.

Run the same commands as `.github/workflows/ci.yml`. Off macOS the `cfg(target_os = "macos")` code is not even compiled, so CI is its first compiler: read such changes twice before pushing.

**Done when** all those commands pass and every criterion has its proof, or is listed as a check for a person.

## 5. Open the pull request

Push the branch and open a pull request to `main` with the label `agent` and this body:

```markdown
Closes #<n>

## Co się zmienia

<what the child or parent will notice, then how it works, briefly>

## Kryteria

| Kryterium | Dowód |
|---|---|
| <criterion from the ticket> | <test name, command output, or "do sprawdzenia ręcznie"> |

## Przed i po

- **Przed:** <red output>
- **Po:** <green output>

## Do sprawdzenia ręcznie

<steps for the owner, or "nic">
```

For rework, push to the same branch instead, update the body where it is no longer true, comment how each finding was resolved or why it is wrong, and mark a draft as ready. A round of rework always ends with a new commit, because only a new head gets a new review: when no file had to change, push one made with `git commit --allow-empty`.

Then `gh pr checks <pr> --watch`. Right after a push it may report no checks; repeat it for up to five minutes. If none appear, look for a conflict with `main`, which keeps CI from starting. Fix a red CI from its log, up to three times.

**Done when** CI is green on the current head and the claim is released. The pull request now waits for `/review-pr` run by a different agent, and then for the owner to merge.

## When stuck

Stop as soon as going on would mean guessing a requirement, or CI is still red after three fixes. Say what was tried, what was found, and the one question to answer or decision to make.

- **No pull request yet:** comment on the ticket, replace `ready-for-agent` with `needs-info` (a question) or `ready-for-human` (work an agent cannot do), and remove the assignee. The owner puts `ready-for-agent` back to queue it again.
- **A pull request is open:** comment there, turn it into a draft and label it `ready-for-human`. Leave the ticket as it is.

Release the claim in both cases.
