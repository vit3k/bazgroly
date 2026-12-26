# Domain Docs

How the engineering skills should consume this repo's domain documentation when exploring the codebase.

## Before exploring, read these

- **`docs/SPEC.md`**: co ma robić v1 i jakich słów używa projekt (kartka, tło, farba, praca).
- **`docs/DECISIONS.md`**: decyzje D1, D2 itd. Pełni rolę ADR-ów. Nowe decyzje dopisuj tutaj jako kolejny numer, nie twórz `docs/adr/`.
- **`GLOSSARY.md`** w katalogu głównym, jeśli powstanie.

If any of these files don't exist, **proceed silently**. Don't flag their absence; don't suggest creating them upfront. The `/domain-modeling` skill (reached via `/grill-with-docs` and `/improve-codebase-architecture`) creates `GLOSSARY.md` lazily when terms actually get resolved.

## File structure

Single-context repo:

```
/
├── GLOSSARY.md          ← jeszcze nie istnieje
├── docs/
│   ├── SPEC.md
│   └── DECISIONS.md
└── src/
```

## Use the project's vocabulary

When your output names a domain concept (in an issue title, a refactor proposal, a hypothesis, a test name), use the term as used in `docs/SPEC.md`, or as defined in `GLOSSARY.md` once it exists. Don't drift to synonyms the glossary explicitly avoids.

If the concept you need isn't there yet, that's a signal: either you're inventing language the project doesn't use (reconsider) or there's a real gap (note it for `/domain-modeling`).

## Flag decision conflicts

If your output contradicts an existing decision, surface it explicitly rather than silently overriding:

> _Contradicts D7 (gumka nie rusza zdjęcia), but worth reopening because…_
