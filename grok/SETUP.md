# Setting up Grok to work on this fork

This is for the fork's owner. It covers how to give Grok access, how a task runs from start to finish, and how to keep it safe.

## 1. Give Grok push access to this fork only

Grok needs a GitHub token to push its branches. Make a **fine-grained** token that covers only this one repository:

1. On GitHub, go to **Settings → Developer settings → Personal access tokens → Fine-grained tokens → Generate new token**.
2. Fill it in:
   - **Token name:** `grok-solidcraft`
   - **Expiration:** 30 days (renew it when it runs out)
   - **Repository access:** *Only select repositories* → `x2kxttw5jt-svg/solidcraft`
   - **Permissions → Repository:**
     - **Contents: Read and write**, so it can push branches;
     - **Metadata: Read-only**, which GitHub requires;
     - leave everything else at *No access*: no pull requests, actions, workflows, settings or secrets.
3. Give the token to Grok however your Grok setup takes credentials (its GitHub integration, or its coding tool's settings). **Never paste the token into a chat** that is saved or shared.

To stop Grok at any time, delete the token on the same GitHub page.

### Optional: block Grok from the important branches

A token can't be limited to certain branches. If you want a hard block, add a ruleset:
- In the repo, go to **Settings → Rules → Rulesets → New branch ruleset**.
- Target `main`, `develop` and `claude/**`, and tick **Restrict updates**.
- Add **yourself (repository admin)** to the bypass list, so that you and Claude's sessions can still push.

Claude's sessions push with your GitHub connection. Test a push from a Claude session after adding the rule. If it is refused, remove `claude/**` from the ruleset.

## 2. How a task runs

1. **Claude writes a brief:** `grok/T<nn>-<slug>.md` on the `grok/tasks` branch, and tells you it's there.
2. **You start Grok** with the prompt in section 3, and give it the brief's link.
3. **Grok works:**
   - it branches from `claude/curves-on-3d-sketch` as `grok/T<nn>-<slug>`;
   - it commits and pushes;
   - it adds `grok/T<nn>-report.md` as its last commit.
4. **You tell Claude:** "Grok pushed T<nn>".
5. **Claude reviews:**
   - it fetches the branch, builds it, runs the tests and clippy, checks the hard rules, and tries it in the app;
   - it pushes `grok/T<nn>-review.md` to `grok/tasks` with **PASS** or **FAIL**.
6. **If it fails:** give Grok the review link and say "Fix what the review lists, on the same branch." Then go back to step 4.
7. **If it passes:** Claude commits the work to `claude/curves-on-3d-sketch`, credits Grok in the commit message, and deletes Grok's branch.

## 3. Links

- **Rules and workflow, for Grok to read first:** https://github.com/x2kxttw5jt-svg/solidcraft/blob/grok/tasks/grok/README.md
- **Briefs and reviews:** https://github.com/x2kxttw5jt-svg/solidcraft/tree/grok/tasks/grok
- **Base branch for its work:** `claude/curves-on-3d-sketch`

## 4. Things to know

- Grok works from a snapshot. If the base branch moves while it works, Claude rebases or merges its branch during the review. Grok doesn't need to keep up.
- Every rule in `grok/README.md` applies to Grok's code exactly as it applies to Claude's. Clean-room, licence and crash-safety breaks are automatic fails.
- Nothing Grok writes goes upstream unless you decide so. The upstream project may want AI-written work to be declared, so check that before anything goes upstream.
