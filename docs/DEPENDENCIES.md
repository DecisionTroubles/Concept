# Dependency supply-chain policy

The goal is to avoid known compromised or malicious dependencies. General vulnerability advisories are reported separately; they are not treated as evidence that a package is malware.

## Controls

- Exact direct npm versions and an exact pnpm package-manager version.
- A committed root pnpm lockfile and one Cargo workspace lockfile.
- Seven-day minimum release age, including strict checks and missing timestamps.
- Trust downgrade protection with lockfile revalidation.
- Exotic transitive sources blocked; unexpected Cargo registries/Git sources rejected by the review script.
- Build scripts denied unless explicitly reviewed for an exact version. Current allowed versions are Tailwind oxide 4.2.1, esbuild 0.27.7, and vue-demi 0.14.10.
- Dependency installation during this work used --ignore-scripts. No downloaded package lifecycle hook was run to perform the review.
- pnpm verifyDepsBeforeRun is error: checking or building never silently installs dependencies.

See the official [pnpm resolution settings](https://pnpm.io/settings/dependency-resolution) and [build policy](https://pnpm.io/settings/build).

## Review command

```sh
pnpm check:dependencies
```

The script reads public manifests/lockfiles and installed package manifests; it does not read credentials or environment files. It queries all locked npm and crates.io versions against the [OSV API](https://google.github.io/osv.dev/), fails on known MAL records, checks Cargo source/checksum metadata, verifies all installed direct npm versions against public registry integrity, and inventories active lifecycle scripts without executing them. Network failures make the review incomplete and return failure.

The machine-readable result is reports/dependency-review.json. A result is tied to its timestamp and lockfiles. Re-run it after changing dependencies and before release. The current scan found zero known malicious matches across 1,095 locked versions, 54 verified direct npm packages (including `effect@4.2.1`), and 104 general advisory matches. The two active lifecycle scripts are esbuild and vue-demi.

## Limits and updates

A clean known-malware result is not proof of safety. Newly compromised releases may precede public detection. Registry integrity means the lock matches the registry artifact; it does not prove the publisher's artifact is benign. Cargo checksums likewise establish artifact consistency rather than publisher intent. The current script does not verify signatures cryptographically or inspect every dependency source file.

Do not disable trust, release-age or script policy to make an install pass. Investigate the specific package/version, review the publisher/official source, and choose an older established version or remove the dependency when practical. The unused Electron/devtools bundle and browser Node polyfill were removed. semver 6 was replaced after the trust policy rejected a downgrade in publication trust.
