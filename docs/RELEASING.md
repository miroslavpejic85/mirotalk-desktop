# Releasing

Releases are built by [`.github/workflows/release.yml`](../.github/workflows/release.yml)
when a version tag (`v*`) is pushed. It builds installers for Windows, macOS (Apple Silicon
and Intel) and Linux and uploads them to a **draft** GitHub release.

No secrets are required: the workflow uses the automatic `GITHUB_TOKEN`. The macOS signing
secrets (`APPLE_*`) are optional. Without them the builds are unsigned and still work, but
macOS and Windows show a warning the first time the app is opened.

## First release (v0.1.0)

The version is already `0.1.0` everywhere. Commit everything, including `package-lock.json`
and `src-tauri/Cargo.lock` (the build installs from these lock files), then:

```bash
git push origin main
git tag v0.1.0
git push origin v0.1.0
```

## Next releases

1. Set the new version in **all three** places (they must match):

   ```bash
   VERSION=0.2.0
   npm version "$VERSION" --no-git-tag-version          # package.json + package-lock.json
   sed -i.bak "s/^version = \".*\"/version = \"$VERSION\"/" src-tauri/Cargo.toml && rm src-tauri/Cargo.toml.bak
   sed -i.bak "s/\"version\": \".*\"/\"version\": \"$VERSION\"/" src-tauri/tauri.conf.json && rm src-tauri/tauri.conf.json.bak
   cargo check --manifest-path src-tauri/Cargo.toml     # refreshes Cargo.lock
   ```

2. In `CHANGELOG.md`, rename `## [Unreleased]` to `## [0.2.0] - YYYY-MM-DD` and add a new
   empty `## [Unreleased]` section above it.

3. Check that everything passes:

   ```bash
   npm run lint && npm test
   ```

4. Commit, tag and push:

   ```bash
   git commit -am "chore: release v$VERSION"
   git push origin main
   git tag "v$VERSION"
   git push origin "v$VERSION"
   ```

## Publish

1. Follow the build under **Actions → Release** (about 10-15 minutes).
2. Open **Releases**, check the draft has the installers for every platform, edit the
   notes (copy them from `CHANGELOG.md`), and click **Publish release**.

Always release by pushing a tag. Running the workflow manually from the Actions tab uses
the branch name (`main`) instead of a version tag.

## If a build fails

Delete the tag, fix the problem, commit, and tag again:

```bash
git tag -d "v$VERSION"
git push origin --delete "v$VERSION"
```

Also delete the draft release on GitHub before re-tagging.
