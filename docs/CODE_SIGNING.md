# Code signing policy

Windows builds of Requestor (`requestor-app.exe`) are signed.
Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org).

Every signed file is built from the source code in this repository by the [release workflow](../.github/workflows/release.yml) on GitHub-hosted runners, and every signing request is approved by hand.

## Team roles

- Committers and reviewers: [Muhsin Caliskan](https://github.com/muhsincaliskan). Pull requests from anyone else are reviewed by a committer before they are merged.
- Approvers: [Muhsin Caliskan](https://github.com/muhsincaliskan), the repository owner.

All team members use multi-factor authentication on GitHub and SignPath.

## Privacy policy

This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it.

The one automatic connection is the update check: when the app starts it asks github.com for the latest release of Requestor. It sends no data about you or your requests. Turn it off in Settings › About › Check for updates.

Requests you send go only to the addresses you enter.

## macOS

Release builds of the macOS app (`Requestor.app`, the `.dmg`) and the `requestor` command-line binary are signed with a Developer ID Application certificate, use the hardened runtime and are notarized by Apple, when the repository has these secrets:

| Secret | Value |
| --- | --- |
| `MACOS_CERTIFICATE_P12_BASE64` | The Developer ID Application certificate and its private key, exported as `.p12` and base64 encoded (`base64 -i developer-id.p12 \| pbcopy`) |
| `MACOS_CERTIFICATE_PASSWORD` | The password chosen when exporting the `.p12` |
| `APPLE_API_KEY_P8` | The contents of the App Store Connect API key file `AuthKey_<KEY_ID>.p8` |
| `APPLE_API_KEY_ID` | The key's Key ID |
| `APPLE_API_ISSUER_ID` | The Issuer ID shown above the keys list in App Store Connect |

Without the certificate secret the release builds ad-hoc signed, as before; without the API key it is signed but not notarized. Pull request and fork builds never sign.

To sign and notarize on a Mac with the certificate in the login keychain:

```
xcrun notarytool store-credentials requestor-notary --key AuthKey_<KEY_ID>.p8 --key-id <KEY_ID> --issuer <ISSUER_ID>
MACOS_SIGN_IDENTITY="Developer ID Application: <Name> (<TEAM_ID>)" MACOS_NOTARY_PROFILE=requestor-notary scripts/bundle-macos.sh aarch64-apple-darwin x86_64-apple-darwin
```
