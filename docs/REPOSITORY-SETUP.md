# Repository preparation

Use a separate clean candidate directory; never initialize or upload the old
development directory with personal data, logs, original captures or build
outputs. Pegasus Control uses GPL-3.0-only with maintainer and copyright attribution to sprit007.

1. Run the two locked Cargo test suites and create a fresh portable package.
2. Confirm the source tree, README, credits and license notices, review a
   current screenshot for privacy before including it.
3. After confirming the repository name/account, initialize Git in the
   candidate. Inspect the staged file list before the first commit.
4. Create an empty **private** GitHub repository, push the first commit, and
   inspect the Windows CI checks. Do not publish or tag a public release yet.
5. Manually run the private portable workflow if desired. It will test, build
   the GUI/tray and create a separate source archive from the same clean Git
   commit. The source collector selects enabled normal/build registry
   packages and verifies the original cached .crate archives against both
   lockfiles. It does not copy personal settings or include optional GPU
   dependencies simply because they appear in the lockfile.
6. Review both outputs (including complete source availability and license
   terms), then prepare v1.0.0 and approve publication only after completing the release checklist.

The matching-source script requires a clean committed Git tree and the
original Cargo archive cache. Its Windows run is not yet verified. The
current production app version stays at 0.36.19.
