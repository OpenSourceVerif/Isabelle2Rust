# Code_Target for Isabelle2026

[Isabelle2026-Code_Target.patch](Isabelle2026-Code_Target.patch) adds
`Code_Target.get_printings` to `src/Tools/Code/code_target.ML` and records
the interface in `NEWS`. It reproduces the separate Isabelle change
`105e21ecfd92b663d894ecba522f76fbdf35260f` used for the Rust tests.
The patch is self-contained. A Git checkout of Isabelle is unnecessary.

## Apply the patch

Run these commands from the root of this repository. Use a fresh,
user-writable Isabelle2026 installation at `$HOME/Isabelle2026`, or adjust
`isa` to its location.

```sh
isa="$HOME/Isabelle2026"
patch_file="$PWD/patches/Isabelle2026-Code_Target.patch"
```

For an unmodified release, check the version and apply the patch once.

```sh
test "$(cat "$isa/etc/ISABELLE_ID")" = 096842708b28 &&
  git -C "$isa" apply --check "$patch_file" &&
  git -C "$isa" apply "$patch_file"
```

If the installation already contains the change, skip application.
The following check succeeds when both changes are present and leaves
the files untouched.

```sh
git -C "$isa" apply --reverse --check "$patch_file"
```

## Build with the patched installation

```sh
export PATH="$isa/bin:$PATH"
isabelle build -b HOL && isabelle build -d . Rust
```

The patched `src/Tools/Code/code_target.ML` has SHA-256
`dfbba29605c39cf7f6d4e362e4dd599b04646773e62cfe40d03b9c94c71fca2e`.
See the [project README](../README.md) for the full test commands.
