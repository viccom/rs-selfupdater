# Security Policy

## Supported versions

The latest minor release receives security fixes. Earlier minors
receive fixes on a best-effort basis — please open an issue and we
will assess.

| Version | Supported          |
|---------|--------------------|
| 0.1.x   | :white_check_mark: |
| < 0.1   | :x:                |

## Reporting a vulnerability

Please report security issues **privately**, not via public GitHub
issues. Use one of:

- **GitHub private vulnerability reporting**: open the
  [Security Advisories](https://github.com/viccom/rs-selfupdater/security/advisories/new)
  page and file a draft advisory. This keeps the discussion
  private until a fix is published.
- **Email**: viccom@users.noreply.github.com (PGP key on request).

Please include:

- A short description of the impact
- A minimal reproduction (code snippet or shell session)
- The crate version, `rustc --version`, and OS / arch
- Whether you intend to disclose publicly and on what timeline

## Response targets

- **Initial acknowledgement**: within 3 business days
- **Triage + impact assessment**: within 7 business days
- **Coordinated disclosure**: a CVE is requested once a fix ships

We follow [coordinated disclosure](https://en.wikipedia.org/wiki/Coordinated_vulnerability_disclosure):
we ask reporters to keep the issue private until a fix is published,
and we credit reporters in the advisory and CHANGELOG unless asked
not to.

## Security model recap

For the design intent and threat model of the crate, see the
[Security model](README.md#security-model) section of the README.
In short:

- HTTPS is enforced for non-localhost URLs.
- SHA256 integrity is enforced (empty hash rejected).
- Minisign (Ed25519) signature verification is **opt-in but
  fail-closed** when configured.
- Per-chunk size caps prevent memory and disk exhaustion DoS.
- A `Mutex` with poison-recovery prevents a single panic from
  permanently bricking the updater.

If you find a way to bypass any of these guarantees, that is a
security issue and we want to know.
