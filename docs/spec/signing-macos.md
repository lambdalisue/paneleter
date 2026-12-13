# macOS signing

Release and local builds use the existing shared `lambdalisue Release`
certificate. The bundle identifier and certificate identify Paneleter across
builds, rather than a particular executable hash. Sharing a signing certificate
does not share app-specific permissions: Paneleter retains its own bundle
identifier. Signing does not grant Accessibility access or replace macOS
permission controls.

## Importing the existing identity

`just macos-import-identity` imports the existing shared signing identity into
the user's login keychain. The import script accepts an optional path to an
existing keychain for isolated build environments. `MACOS_SIGNING_P12` supplies its base64 PKCS#12 data;
`MACOS_SIGNING_PASSWORD` supplies its password. Obtain both from the existing
secret store. The importer never creates a certificate or changes certificate
trust settings.

The importer verifies the certificate's common name and validity. If that
certificate and its private key are already present, repeating the import does
nothing. A different certificate under the same name is an error requiring
review, not a reason to replace it. The fingerprint, not just the name, decides
whether the supplied identity is already imported. If only the matching public
certificate exists, importing its matching private key repairs the identity.

Import permits `/usr/bin/codesign` to use the imported key and marks that key
non-extractable. Any native confirmation belongs to the user. Secret material
is processed in a private temporary directory and deleted after import. Neither
the keychain contents nor the secret inputs belong in the repository or build
artifacts. Do not regenerate the shared certificate during setup or updates.

## Installation

`just install-macos` defaults to the shared `lambdalisue Release` identity.
Missing or unusable identities fail installation before replacing the old app.
There is no silent fallback to ad-hoc signing. Existing configuration and
snapshots are preserved.

`PANELETER_CODESIGN_IDENTITY` explicitly selects another existing signing
identity; otherwise `APPLE_SIGNING_IDENTITY`, when set, is used. These override
the shared default. An explicitly empty identity is an error. An explicit value
of `-` requests ad-hoc signing for disposable builds and CI, with a warning that
permission continuity is not preserved. Explicit overrides do not modify the
keychain or create certificate state.

Signature verification must succeed before publication. Preserve the shared
certificate and bundle identifier across updates. Certificate renewal or
changing signers can change the designated requirement and require app
permissions again.

The transition from an ad-hoc build requires one new manual Accessibility
grant. Later builds signed by the same certificate retain the same requirement;
permissions can still be revoked by the user or OS. Self-signing does not imply
notarization or Developer ID distribution trust.
