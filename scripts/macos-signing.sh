#!/usr/bin/env bash
# Sourced by bundle-macos.sh. Signs with the Developer ID identity in
# MACOS_SIGN_IDENTITY (ad-hoc when unset) and notarizes when notary
# credentials are set: either APPLE_API_KEY_PATH, APPLE_API_KEY_ID and
# APPLE_API_ISSUER (App Store Connect API key), or MACOS_NOTARY_PROFILE
# (a profile saved with `xcrun notarytool store-credentials`).

AD_HOC_IDENTITY="-"
NOTARY_ACCEPTED="status: Accepted"
NOTARY_ID_PATTERN='^[[:space:]]*id:[[:space:]]*'

signing_identity() {
  printf '%s' "${MACOS_SIGN_IDENTITY:-$AD_HOC_IDENTITY}"
}

is_developer_signing() {
  [ "$(signing_identity)" != "$AD_HOC_IDENTITY" ]
}

has_notary_credentials() {
  [ -n "${MACOS_NOTARY_PROFILE:-}" ] && return 0
  [ -n "${APPLE_API_KEY_PATH:-}" ] && [ -n "${APPLE_API_KEY_ID:-}" ] && [ -n "${APPLE_API_ISSUER:-}" ]
}

notary_credentials() {
  if [ -n "${MACOS_NOTARY_PROFILE:-}" ]; then
    printf '%s\n' --keychain-profile "$MACOS_NOTARY_PROFILE"
  else
    printf '%s\n' --key "$APPLE_API_KEY_PATH" --key-id "$APPLE_API_KEY_ID" --issuer "$APPLE_API_ISSUER"
  fi
}

sign_code() {
  if ! command -v codesign >/dev/null 2>&1; then
    echo "codesign not found, skipping signing of $1" >&2
    return 0
  fi
  if is_developer_signing; then
    codesign --force --options runtime --timestamp -s "$(signing_identity)" "$1"
    codesign --verify --strict --verbose=2 "$1"
  else
    codesign --force -s "$AD_HOC_IDENTITY" "$1"
  fi
}

sign_disk_image() {
  is_developer_signing || return 0
  codesign --force --timestamp -s "$(signing_identity)" "$1"
}

should_notarize() {
  is_developer_signing && has_notary_credentials
}

notarize() {
  local submission="$1" output submission_id
  local credentials=()
  while IFS= read -r part; do credentials+=("$part"); done < <(notary_credentials)
  output="$(xcrun notarytool submit "$submission" "${credentials[@]}" --wait 2>&1)" || true
  echo "$output"
  if ! grep -q "$NOTARY_ACCEPTED" <<<"$output"; then
    submission_id="$(grep -m 1 "$NOTARY_ID_PATTERN" <<<"$output" | sed "s/$NOTARY_ID_PATTERN//")"
    [ -n "$submission_id" ] && xcrun notarytool log "$submission_id" "${credentials[@]}" >&2 || true
    fail "notarization of $submission was not accepted"
  fi
}

notarize_bundle() {
  local app_dir="$1" cli_path="$2"
  should_notarize || {
    is_developer_signing && echo "no notary credentials, skipping notarization" >&2
    return 0
  }
  local staging submission
  staging="$(mktemp -d)"
  submission="$staging/notarize.zip"
  ditto -c -k --keepParent "$app_dir" "$submission"
  ditto -c -k "$cli_path" "$staging/cli.zip"
  notarize "$submission"
  notarize "$staging/cli.zip"
  xcrun stapler staple "$app_dir"
  spctl --assess --type execute --verbose=2 "$app_dir"
  rm -rf "$staging"
}

notarize_disk_image() {
  should_notarize || return 0
  notarize "$1"
  xcrun stapler staple "$1"
  spctl --assess --type open --context context:primary-signature --verbose=2 "$1"
}
