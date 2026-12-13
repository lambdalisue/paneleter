# Reuse the shared signing identity for macOS installs

Status: Accepted

## Decision

Use the existing shared release certificate for macOS releases and local
installs. Keep Paneleter's bundle identifier stable. Import an existing identity
when needed; never generate a per-app replacement during setup or silently
fall back to ad-hoc signing.

## Alternatives considered

- Ad-hoc signing. Its default requirement identifies one build hash, so replacing
  the executable can discard the identity associated with privacy permissions.
- An identifier-only designated requirement. It does not authenticate the
  signer and would let unrelated code claim the same identity.
- Generate a Paneleter-specific certificate. It duplicates managed signing
  credentials and diverges from the shared release signing policy.
- Require an Apple Developer ID for local use. It adds a distribution credential
  requirement to local development; existing identities remain selectable.

## Consequences

- Release and local updates can preserve the same app identity.
- The shared certificate must survive rebuilds and must not be regenerated.
- The app's bundle identifier keeps its permission identity distinct from other
  apps using the same signer.
- Switching from ad-hoc signing requires a new manual Accessibility grant;
  signing never grants that permission itself.
- Both signing and signature verification must succeed before publication.

## Context

Repeated local updates requested Accessibility permission when every build was
ad-hoc signed. Adroit Chat already uses the shared certificate. Apple's
[Code Signing Tasks](https://developer.apple.com/library/archive/documentation/Security/Conceptual/CodeSigningGuide/Procedures/Procedures.html)
explains that a self-signed certificate can validate a designated requirement
and distinguish versions from the same signer, without implying notarization.
