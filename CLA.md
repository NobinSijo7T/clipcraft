# ClipCraft Contributor License Agreement (CLA)

**Important Notice:** This agreement governs Contributions submitted to **ClipCraft** (`https://github.com/NobinSijo7T/clipcraft`). It is designed to protect both Contributors and the ClipCraft project while keeping ClipCraft under the **ClipCraft Project-Only Source-Available License, Version 1.0** (`LICENSE`). **Do not treat this document as formal legal advice; several provisions should be reviewed by qualified legal counsel before relying on them in disputes.**

---

## 1. Parties

- **"You"** (or **"Contributor"**) means the individual or legal entity submitting a Contribution to ClipCraft.
- **"ClipCraft Maintainer"** / **"Copyright Holder"** means `[LEGAL NAME OF COPYRIGHT HOLDER]` (GitHub: `NobinSijo7T`), and any designated project successors.

---

## 2. You Retain Your Copyright Ownership

Submitting a Contribution to ClipCraft **does not transfer or assign your copyright ownership** to the ClipCraft Maintainer.

- You remain the copyright owner of any original code, documentation, tests, or assets you create from scratch.
- You remain free to reuse **code that you independently created and solely own** outside ClipCraft, provided you do not extract, copy, or redistribute ClipCraft's existing code, architecture, modules, or assets in violation of `LICENSE`.

---

## 3. Rights You Grant to ClipCraft

In exchange for ClipCraft's consideration and potential inclusion of your Contribution, you grant the ClipCraft Maintainer and the ClipCraft project a:

- **Worldwide, non-exclusive, perpetual, irrevocable, royalty-free, transferable, and sublicensable copyright licence** to:
  1. Incorporate your Contribution into ClipCraft.
  2. Copy, modify, refactor, translate, optimise, and maintain your Contribution as part of ClipCraft.
  3. Build, package, and distribute your Contribution (in both source and compiled binary forms, including official Fedora `.rpm`, Debian/Ubuntu `.deb`, and GitHub release artifacts) under ClipCraft's `LICENSE` or successor ClipCraft licences approved by the Maintainer.
  4. Maintain and continue the ClipCraft project long-term without requiring individual re-approval for maintenance edits or releases.

- **Patent Licence (Scope-Limited):** To the extent your Contribution necessarily infringes patent claims that you own or have the right to licence, you grant a **worldwide, non-exclusive, perpetual, irrevocable, royalty-free patent licence** strictly covering the incorporation, making, using, modifying, and distribution of your Contribution within ClipCraft releases.

*(Note: Why are these rights non-exclusive yet perpetual and irrevocable once merged? Once a Contribution is merged into `test` and released in `.rpm`/`.deb` builds on `main`, removing a contributor's patch retroactively could break downstream installations or block security maintenance. Meanwhile, non-exclusivity preserves your copyright ownership of your original standalone work.)*

---

## 4. How Third Parties Receive ClipCraft

Because ClipCraft is licensed under the **ClipCraft Project-Only Source-Available License, Version 1.0** (`LICENSE`):

- You accept that approved Contributions included in ClipCraft are distributed to end users and contributors under `LICENSE` (a source-available, project-restricted licence, **not** an OSI-approved open-source licence).
- Third-party recipients of ClipCraft do **not** receive general permission to copy your incorporated Contribution or ClipCraft's code into unrelated projects without prior written permission from the Copyright Holder (except for code you independently own outside ClipCraft).

---

## 5. Contributor Representations and Disclosed Third-Party Material

By submitting a pull request to `test` or otherwise contributing to ClipCraft, you confirm that:

1. **Originality & Authority:** Your Contribution is your original creation, or you hold the necessary copyright/employer authorisation and licences to submit it under these terms.
2. **No Incompatible Code:** You have not copied code from proprietary repositories, unlicensed snippets, or incompatible GPL/copyleft or third-party projects into ClipCraft.
3. **Preserved Notices:** You have preserved all existing copyright, author, and licence notices in files you modified.
4. **Disclosures:** Any third-party crate, algorithm source, font, icon, or image introduced by your pull request is explicitly disclosed in the PR description with its exact upstream licence.
5. **No Unauthorised Employer Claims:** If your employment contract grants an employer rights over software you write, you have obtained any required written waiver or employer consent prior to submitting.
6. **As-Is Submission:** Unless separately agreed in writing, you provide your Contribution on an "as is" basis without warranties.

---

## 6. How Acceptance Is Recorded

Until automated CLA-signing bots or written records are configured by the repository owner (`[CONFIGURE ELECTRONIC OR WRITTEN CLA SIGN-OFF MECHANISM IF REQUIRED]`), checking the CLA acknowledgement box in `.github/PULL_REQUEST_TEMPLATE.md` and opening a pull request against the `test` branch indicates your acceptance of this Agreement for that Contribution.

---

## Legal Review Notice (Maintainer Checklist)

Have legal counsel verify:

1. Exact legal entity or individual name for `[LEGAL NAME OF COPYRIGHT HOLDER]`.
2. Whether clickwrap / PR-checkbox confirmation satisfies written-signature or evidentiary requirements for patent/copyright grants in your jurisdiction.
3. Employer-IP verification procedures if corporate contributors participate.
4. Exact notice wording if ClipCraft's licensing terms ever evolve cleanly in future versions.
