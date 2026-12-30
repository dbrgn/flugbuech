# Release Checklist

See "Versioning and Releases" in `README.md` for background.

1. Update `main` and make sure that CI is green:

       git switch main && git pull

2. Choose the new version (without `v` prefix):

       export VERSION=X.Y.Z

3. Bump the version:

       sed -i "0,/^version = \".*\"/s//version = \"$VERSION\"/" Cargo.toml
       cargo update --workspace flugbuech-api
       (cd frontend && npm version "$VERSION" --no-git-tag-version)

4. Turn the `[Unreleased]` changelog section into the release section, and
   add a new empty `[Unreleased]` section above it:

       sed -i "s/^## \[Unreleased\]$/## [Unreleased]\n\n## [$VERSION](https:\/\/github.com\/dbrgn\/flugbuech\/tree\/v${VERSION}) - $(date +%F)/" CHANGELOG.md

   Then review the entries in `CHANGELOG.md`.

5. Verify the version and preview the release notes:

       scripts/check-version.sh "v$VERSION"
       scripts/changelog-section.sh "$VERSION"

6. Commit, tag and push:

       git commit -am "Release v$VERSION"
       git tag -a "v$VERSION" -m "Release v$VERSION"
       git push origin main "v$VERSION"

7. Check that the release workflow succeeded: GitHub release created, Docker
   images `X.Y.Z`, `X.Y` and `latest` pushed.

If the workflow fails before the GitHub release is created, delete the tag,
fix the problem, and tag again:

    git tag -d "v$VERSION" && git push origin ":refs/tags/v$VERSION"
