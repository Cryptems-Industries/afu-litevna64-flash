# Contributing

Thanks for helping to improve `litevna64-flash`!

## License of contributions

This project is licensed under version 3 of the GNU General Public License
only (GPL-3.0-only), see [LICENSE](LICENSE). This applies to every file in
the repository unless the file states otherwise.

By submitting a contribution (a pull request, patch, or any other code,
documentation or other material sent to this project), you agree that:

1. your contribution is licensed under GPL-3.0-only, the same license as the
   project ("inbound = outbound"), with no further terms;
2. you created it yourself, or you otherwise have the right to submit it
   under that license. If you wrote it as part of your job, your employer
   may own the rights (§ 69b UrhG): then you need its permission. If it
   comes from another source, that source must be under a license
   compatible with GPL-3.0-only, and you name it in the pull request;
3. you are of age (18 or older), or your parents or legal guardians have
   agreed that you may license your contribution under these terms;
4. you certify the [Developer Certificate of Origin 1.1](DCO) for every
   commit by signing it off (see below).

You keep the copyright in your contribution. No copyright assignment or
contributor license agreement is needed, and the project will not offer
your contribution under any other license.

## Sign-off (DCO)

Every commit must end with a `Signed-off-by` line with your name and an
email address you can be reached at:

```text
Signed-off-by: Jane Doe <jane@example.org>
```

`git commit -s` adds it for you. With the sign-off you certify the
[Developer Certificate of Origin 1.1](DCO) for that commit, which records
that you agreed to the terms above. Pull requests with commits that are not
signed off cannot be merged; the "DCO" check on the pull request shows
which ones. To sign off commits you already made, either run
`git rebase --signoff master` (or the branch you started from) and
force-push, or add one remediation commit that signs them off, as the
details of the "DCO" check explain.

You may use a pseudonym you are commonly known by, and the GitHub
`noreply` address of your account instead of a private email address.

## Privacy

When you contribute, the project stores and publishes the personal data
contained in your contribution: your name or pseudonym and email address in
the commit metadata and sign-off, your GitHub user name, and the content and
dates of your commits and comments.

- **Purpose and legal basis:** to credit you as an author, to comply with
  the license (GPL-3.0 section 5 asks that changes carry notices of who
  made them) and to be able to prove that each contribution was licensed.
  This is necessary for the contribution you offer (Art. 6(1)(b) GDPR) and
  in the project's legitimate interest (Art. 6(1)(f) GDPR).
- **Recipients:** the data is public. Anyone can read, copy and
  redistribute the repository and its history, as the license allows.
  GitHub processes the data as the operator of its platform, under its own
  privacy statement.
- **Storage period:** without limit, as part of the project history. The
  history cannot be changed afterwards without breaking every copy of it,
  and the record is needed to prove the license of the code (Art. 17(3)(e)
  GDPR). We can, however, add a `.mailmap` entry so that current releases
  show a changed name or address.
- **Your rights:** you have the rights of access, rectification,
  restriction, objection and, within the limits above, erasure (Art. 15 to
  21 GDPR), and the right to complain to a data protection supervisory
  authority.
- **Controller and contact:** Leif Preuß (DM7OWL), reachable through the
  GitHub organization
  [Cryptems-Industries](https://github.com/Cryptems-Industries). For a
  privacy request, open an issue in this repository titled
  "Privacy request" that contains no personal details; we will reply there
  and agree on a non-public way to handle your request.

## Making changes

- Use the Rust toolchain pinned in `rust-toolchain.toml`.
- Keep a change focused on one thing, and add tests for new behaviour and
  for bug fixes.
- Before you open a pull request, make sure these pass:

  ```sh
  cargo fmt --all --check
  cargo clippy --workspace --all-targets --all-features -- -D warnings
  cargo test --workspace --all-features
  ```

- If you add a dependency, say why it is needed and check that its license
  is compatible with GPL-3.0 (MIT, Apache-2.0, BSD, ISC, Zlib and MPL-2.0
  are).
- Testing on a real device is welcome: mention in the pull request which
  device, firmware and operating system you used.
