# Preparing a release

Keep development builds and personal mouse settings separate from the repository.

1. Update the application version, Cargo manifests and lockfiles, Windows version resources, source directions and changelog together.
2. Run the Windows checks and review the results.
3. Run the **Portable build** workflow on the intended release commit. Confirm the build when asked. It creates both a portable ZIP and a matching source ZIP for review; it does not publish a release. After the repository becomes public, the workflow only accepts version tags.
4. Verify the ZIP checksums, source contents, third-party notices and a short portable smoke test.
5. Review and approve the release checklist. Tag the verified commit and publish the portable ZIP, matching source ZIP and SHA256SUMS.txt together.

The source-archive script requires a clean Git revision and the matching original Cargo source archives. It is intended for the default Windows x64 build. Optional graphics configurations require their own dependency and license review.
