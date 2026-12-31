# Windows releases

## Repository setup

Enable GitHub Actions. A ruleset protecting `v*` tags is recommended and optional. Only grant push access to trusted maintainers. Review code before tagging. Build jobs have read access. Only the publish job receives write access and it never runs the downloaded executables.

## Prepare a version

1. Set the stable version in Cargo.toml, update Cargo.lock with `cargo check`, and review the changelog. Keep unrelated dependency changes out of the release.
2. Run `./scripts/release.ps1 -Tag v1.0.0` with the matching version to test packaging locally. Public access is the default. Use `-PublicReleases:$false` for a private build. The workflow selects the mode automatically from repository visibility. Private installs require GitHub CLI. After changing visibility, publish a new version.
3. Commit and push the reviewed files, including the workflow. Tag the exact commit only when ready to publish. For version 1.0.0 run `git tag v1.0.0` followed by `git push origin v1.0.0`.

## Retry an existing tag

After pushing a workflow fix to the default branch, open Actions → Windows release → Run workflow. Select the default branch and enter the existing tag, for example `v1.0.0`. The current workflow checks out the code and packaging scripts at that tag. It verifies the built commit against the remote tag before publishing. This does not move the tag. A successful manual run publishes a release.

## Checks and recovery

Windows x64 runs formatting, Clippy, locked tests for both access modes and an isolated installer lifecycle test. Audio tests marked ignored require a real endpoint and should run on a Windows desktop before tagging. The installer and portable build remain unsigned until a signing certificate is available.

The build stages four files under target/publication. The versioned installer is required by existing update clients. Voluminuss-Setup.exe is a byte-identical alias. The portable executable has a versioned name. SHA256SUMS.txt covers all three executables.

The publisher verifies the local manifest, visibility and tag commit before creating a draft with generated notes. It checks all four uploaded names, states and SHA-256 digests before publishing. A failure leaves any draft intact. Inspect the failed run and draft, verify the assets and notes before completing it manually, or remove only the failed draft before retrying the original run. Do not move an existing release tag. A published version is never overwritten.
