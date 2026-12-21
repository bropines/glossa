# Publishing Glossa in WinGet

The release workflow attaches three manifests to each release. Publication
in the community repository is a separate maintainer action. Until it is
complete, use the [direct installer](../../docs/install.md#one-command-installation).

1. Pick a **published** stable release. Download its three
   `Bropines.Glossa*.yaml` files into an otherwise empty directory. Check
   that the x64 and arm64 URLs are public and the installer hashes match.
   Use the generated files from the same tag. The templates in this folder
   still contain placeholders. Check the package ID before preparing the PR
   with `winget search --id Bropines.Glossa --exact --source winget`.
2. Run `winget validate --manifest <directory>`. Follow Microsoft's
   [validation and Windows Sandbox instructions](https://learn.microsoft.com/windows/package-manager/package/repository)
   to test installation, upgrade and removal. Check both user and machine
   scopes and the matching Inno uninstall key. Inside a disposable test
   system where local manifests are enabled, use
   `winget install --manifest <directory> --scope user` and repeat with
   `--scope machine` on a fresh system. Run `glossa-cli.exe --version` from the
   installation directory. Setup does not add it to PATH. Check that
   upgrades preserve settings and uninstall removes the installed binaries.
3. After maintainer approval, fork the community repository and submit
   a pull request containing just the three manifests to
   [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs) under
   `manifests/b/Bropines/Glossa/<version>/`. Follow the repository's PR
   template, review the validation results and address any requested changes.
4. After the merge and catalogue refresh, verify
   `winget install --id Bropines.Glossa --exact --source winget` in a clean
   Windows environment. Only then list that command in the user guides.
   Repeat the validation and submission for each new stable version.
