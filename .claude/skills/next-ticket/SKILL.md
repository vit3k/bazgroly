---
name: next-ticket
description: Take one ticket from the ready-for-agent queue to an open pull request with green CI. Use when asked to work the next ticket, a given ticket number, or the agent factory queue.
---

# Next ticket

One run delivers one thing: a pull request with green CI, or a ticket handed back with the reason. Read `docs/agents/factory.md` first; it defines the labels, **trusted** text and the **verdict**.

## 1. Choose the work

Take the first that applies:

1. **A ticket or pull request number was given.** Use it.
2. **Rework.** The oldest open `agent` pull request without `ready-for-human` whose current head has the verdict `changes`, has red CI, or conflicts with `main`. Check out its branch, address every blocking finding, resolve conflicts by merging `main` in, and continue from step 4.
3. **Two or more `agent` pull requests are open.** End the run and say so: the owner's reading time is the bottleneck.
4. **A new ticket.** The oldest from this list that has no open blockers:

   ```bash
   gh issue list --search 'is:open label:ready-for-agent no:assignee -linked:pr sort:created-asc' --json number,title,labels
   gh api 'repos/{owner}/{repo}/issues/<n>' --jq .issue_dependencies_summary.blocked_by
   ```

   Outside macOS (`uname` is not `Darwin`) also skip tickets labelled `mac`.

Claim a ticket before any other work: `gh issue edit <n> --add-assignee @me`.

**Done when** exactly one ticket or pull request is claimed, or the run has ended with the reason stated.

## 2. Understand it

Read the ticket with its comments, `docs/SPEC.md`, `docs/DECISIONS.md` and the code involved. Write down for each acceptance criterion how it will be proved: an automated test, a command, or a check only a person can make (pen, tablet, look on a real screen).

**Done when** every criterion has a proof planned. If one is ambiguous, contradicts a decision, or cannot be met, the ticket is stuck.

## 3. Go red

Branch from fresh `origin/main` as `agent/<n>-<slug>`, unless the session was given a branch to use. On the owner's own computer work in a separate git worktree, so their checkout stays as it was.

Write the test first and watch it go **red** for the reason the ticket describes. When the behaviour sits in the window code, move the decision into a plain function and test that. A refactoring ticket has no red test; its proof is that the existing tests pass with their expectations untouched.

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

For rework, push to the same branch instead, update the body where it is no longer true, and comment how each finding was resolved.

Then `gh pr checks <pr> --watch`. Fix a red CI from its log, up to three times.

**Done when** CI is green on the current head. The pull request now waits for `/review-pr` run by a different agent, and then for the owner to merge.

## When stuck

Stop as soon as going on would mean guessing a requirement, or CI is still red after three fixes. Then:

1. Comment on the ticket what was tried, what was found, and the one question to answer or decision to make.
2. Replace `ready-for-agent` with `needs-info` (a question) or `ready-for-human` (work an agent cannot do), and remove the assignee.
3. Turn a pull request that is already open into a draft labelled `ready-for-human`.
