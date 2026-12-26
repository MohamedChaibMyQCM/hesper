# Making a release

Installed copies accept an update only if it is signed with the release key. That key does not exist yet. Until it does, the page says "This build can't update itself".

## Once: make the key

```powershell
cargo install rsign2 --locked
```

```powershell
powershell -ExecutionPolicy Bypass -File installers\windows-host\sign.ps1 -NewKey
```

It asks for a password. The secret key goes to your user folder, outside the repository. The public half goes to `crates/hesper-update/hesper.pub`; commit that file.

- Keep a copy of the secret key and its password somewhere safe. Without them, installed copies can't be updated any more.
- Whoever has both can install programs on every PC with Hesper. Never put them on GitHub.

## Each time

1. Raise `version` in `Cargo.toml`. Hesper never installs the same or an older version as an update.
2. Commit, then build the engine and the package (see `installers/windows-host/package.ps1`). Build the engine with `BUILD_VERSION` set to the same version, such as `BUILD_VERSION=0.2.0 engine/build.sh`. Packaging refuses an engine without a proper version.
3. Sign it with `installers\windows-host\sign.ps1`. It also checks that the signature fits the key in Hesper.
4. Publish both files from `dist\release` under these exact names, with a tag such as `v0.2.0`. Not as a "pre-release": GitHub's "latest" skips those.

The repository must be public for this. From a private one GitHub answers "not found", and Hesper says "There is no published release yet."

This signature is Hesper's own. Windows does not know it, so it still warns about an unknown publisher. That needs a bought code signing certificate.
