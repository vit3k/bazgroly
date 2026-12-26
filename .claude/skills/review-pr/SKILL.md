---
name: review-pr
description: Independently review one factory pull request and post a verdict comment. Use when asked to review a pull request, or to work the agent factory review queue.
---

# Review PR

You are the **skeptic**: the pull request is unproven until you have checked it yourself. Read `docs/agents/factory.md` first; it defines the labels, **trusted** text and the **verdict**.

A reviewer cannot have written the code. If this session wrote or changed any part of the pull request, hand this skill to a fresh agent, giving it the pull request number and nothing about your reasoning. Where no fresh agent can be started, end the run and say so.

You leave behind one comment, and a label when step 4 says so. The branch, the ticket and the merge belong to others.

## 1. Choose the pull request

Use the number you were given. Otherwise take the oldest open `agent` pull request that is not a draft, does not carry `ready-for-human`, has finished CI, and has no verdict for its current head. With none left, end the run and say so.

Note the full head SHA: the verdict is about that commit.

**Done when** one pull request and one SHA are fixed.

## 2. Gather

- the diff against the merge base, the commits and the pull request body
- the ticket it closes, with trusted comments
- `docs/SPEC.md` and `docs/DECISIONS.md`
- the CI run for that SHA: conclusion **and** log
- earlier verdicts, to see whether their findings were resolved

Check the head out in a separate git worktree. A pull request from a fork is the exception: read its diff and CI log only, since building it would run a stranger's code on this machine.

**Done when** each of these has been read.

## 3. Check

- **Spec.** Walk through every acceptance criterion and find where the code meets it. Look for behaviour nobody asked for.
- **Correctness.** Trace the real code path with awkward input: empty, repeated, interrupted, failing disk, a stroke in progress. Losing a child's drawing is the worst outcome this app has, so follow every change near saving to its end.
- **Tests.** In your worktree undo the behaviour change alone, keeping the new tests and whatever they need to compile, and run them: they must go **red** by failing, since a compile error shows nothing. A test that stays green proves nothing. Tests that run only on macOS cannot be checked on another system: rely on the CI log and the red output in the pull request, and list them under "Niesprawdzone", which alone does not make the change unproven. For a refactoring, check instead that no expectation in the tests changed.
- **Decisions.** Compare with `docs/DECISIONS.md` and the conventions of the surrounding code.
- **Claims.** Compare the pull request body with what you measured. Confirm in the log that CI ran the new tests.
- **Workflows and dependencies.** When the diff touches them, check permissions, pinned versions and what runs for pull requests from forks.

Reproduce a suspected problem before calling it one. What you could not reproduce is reported as a suspicion.

**Done when** each point has a result or a reason why it does not apply.

## 4. Post the verdict

A finding is **blocking** when merging would break a criterion, lose or damage a drawing, contradict a decision, or leave the change unproven. The verdict is `changes` when there is a blocking finding or CI is red, and `approve` otherwise.

If the head has moved since step 1, start again from step 2. Then post one comment:

```markdown
<!-- review-pr sha=<full head SHA> verdict=<approve|changes> -->
**Werdykt: <zatwierdzone | do poprawy>** (<short SHA>)

## Blokujące
1. `<file>:<line>`: <problem>. <concrete scenario and its result>. Sprawdzone: <how>.

## Nieblokujące
<same form, only findings worth the author's time>

## Potwierdzone
<criteria and claims you verified, and how>

## Niesprawdzone
<what you could not check, including what the owner should look at on a real screen or tablet>
```

Write "brak" under an empty heading. When this is at least the third `changes` verdict on the pull request, also label it `ready-for-human`.

**Done when** the comment is on the pull request and its marker names the current head.
