# Contributing to LoFile

Thank you for helping! Everything goes to **`main`**. It is always the next
version, and the [README](README.md) and the [changelog](CHANGELOG.md) say which
one that is.

## Send a change

1. **Open an [issue](https://github.com/hschauhan/lofile/issues) first,** or find
   the one that is there. For something new, please wait until we have agreed on
   it, so that your work is not in vain.
2. **Make a branch from `main`.** One branch for one issue.
3. **Write a test** that fails without your change. LoFile takes files from
   other computers, so please also think of what somebody could do on purpose.
4. **Add a line to the changelog,** under "What's new" or "What's fixed", with
   the number of the issue.
5. **Check it:**

   ```
   cargo fmt --check
   cargo clippy --all-targets
   cargo test
   ```

6. **Open a pull request to `main`.** Write `Fixes #123` in the commit message,
   and sign it off with `git commit -s`.

Pull requests are added with "Rebase and merge", so every commit stays in the
history. Please make each one a complete step with a clear message. If `main`
has moved on, rebase your branch. Do not merge `main` into it.

**After a change of the libraries,** write their licences again. A test fails if
one is missing:

    cargo run --example licences > assets/LICENCES.txt

**After a change of the network side,** run the scripts in `tests/network` in a
test VM. They make separate systems and send files between them.

The engine comes from [LocalSend](https://github.com/localsend/localsend) and is
used unchanged. If something is wrong in it, please report it there.

## How a release is made

1. A pull request "Release 0.1.0-alpha.2" puts the date into the changelog and
   the new version into the README.
2. The tag `v0.1.0-alpha.2` goes on that commit. The packages are built from the
   tag, and it never changes.
3. The very next commit is "Start 0.1.0-alpha.3". It raises the version number
   and begins a new entry in the changelog. Nothing else is merged between the
   release and this commit.

So everything between a "Start" and the tag is part of that version.
