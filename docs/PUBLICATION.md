# Distribution checklist

Official downloads and matching CAB and Bzip2 relink kits are available from [RZip Releases](https://github.com/norbertkapuy/RZip/releases). Compare the downloaded files with SHA256SUMS for that release.

Before distributing a build, review the following items.

- Check the [license](../LICENSE), [artwork exclusions](../NOTICE), [dependency inventory](LICENCES.md) and [third-party notices](licences/THIRD_PARTY.txt). Review the RAR provenance notes separately.
- Follow the [build and test guide](development.md). Check the packaged application and Finder extension on the target Mac.
- Include the matching [CAB and Bzip2 relink kit and instructions](CAB.md) and verify that the application can be relinked.
- For independent distributions, configure your own update feed and signing key or disable updates. Document the signing and notarization status of the distributed build.
