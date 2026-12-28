# Publishing OpenBud

1. Update the Rust manifests and locks, Tauri config, web package and changelog. Write `docs/releases/vX.Y.Z.md` with the exact seven filenames. Run `python3 .github/scripts/test_stage.py` from the root with Python 3.11 or later.
2. Push to main. Wait for CI and Desktop packages to succeed on that commit. The desktop workflow extracts and checks Linux packages, Windows installers and both Mac images. These checks do not exercise every installation or OS trust prompt.
3. Push a new lightweight tag `vX.Y.Z` at the verified main commit. The tag triggers publication. The workflow downloads that commit's verified artifacts, validates their names and versions, and generates SHA256SUMS.txt.
4. One job uploads the seven packages and checksum file to a draft. It downloads the draft assets and verifies all checksums before marking the release public and latest. If a job fails, inspect the failed step before rerunning it. The publisher can resume its own draft and refuses to overwrite a public release.

Keep the GitHub Actions artifacts available until publication. If they expire, rerun the package workflow on the same commit before retrying the release. Never move an already published tag.
