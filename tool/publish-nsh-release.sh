#!/usr/bin/env bash
# CI only: promote the signed artifact from this exact validated main commit.
set -euo pipefail
artifact=${1:?Usage: publish-nsh-release.sh ARTIFACT_DIR}
: "${GITHUB_SHA:?}" "${GITHUB_REPOSITORY:?}" "${GITHUB_RUN_ID:?}" "${RELEASE_TAG:?}" "${GITHUB_STEP_SUMMARY:?}"
[[ ${GITHUB_REF:-} == refs/heads/main && ${GITHUB_EVENT_NAME:-} == push ]]
[[ $(git rev-parse HEAD) == "$GITHUB_SHA" ]]
tag=$(python3 tool/release.py intent)
[[ -n "$tag" && "$tag" == "$RELEASE_TAG" ]]
[[ -s "$artifact/NaviWealth.apk" ]]

# Publish jobs are serialized. An older run finishing late must never replace
# the in-app updater's latest release. Fail closed if the API is unavailable.
latest=$(gh release view --json tagName --jq .tagName)
python3 -B - "$tag" "$latest" <<'PY'
import sys
sys.path.insert(0, "tool")
from release import read_metadata, tag_version, version_tuple

tag, latest = sys.argv[1:]
current_version, current_build = read_metadata("HEAD")
latest_version, latest_build = read_metadata(f"refs/tags/{latest}")
if latest_version != tag_version(latest):
    raise SystemExit(f"Latest release {latest} has inconsistent metadata")
if tag != latest and (version_tuple(current_version) <= version_tuple(latest_version)
                      or current_build <= latest_build):
    raise SystemExit(f"Release {tag} must have newer version and build than {latest}")
PY

title=$(git log -1 --format=%s)
# Never re-point an existing release tag, including on a failed-job retry.
if git show-ref --verify --quiet "refs/tags/$tag"; then
  [[ $(git rev-parse "refs/tags/$tag^{commit}") == "$GITHUB_SHA" ]] || {
    echo "Release tag $tag belongs to a different commit." >&2; exit 1;
  }
fi
# Use the same actual release check for a first publication and a retry.
verify_published() {
  local release
  release=$(gh release view "$tag" --json isDraft,assets,url)
  jq -e '.isDraft == false and ([.assets[].name] | sort) == (["NaviWealth.apk", "latest.json", "SHA256SUMS"] | sort) and all(.assets[]; .size > 0)' <<< "$release" >/dev/null
  [[ $(gh release view --json tagName --jq .tagName) == "$tag" ]]
  printf 'Published release: %s\n' "$(jq -r .url <<< "$release")" | tee -a "$GITHUB_STEP_SUMMARY"
}
# A completed release is immutable. A published release must contain all files.
if release=$(gh release view "$tag" --json isDraft,assets,url 2>/dev/null); then
  if [[ $(jq -r .isDraft <<< "$release") == false ]]; then
    git show-ref --verify --quiet "refs/tags/$tag"
    verify_published
    exit 0
  fi
  draft=true
else
  draft=false
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
notes="$work/notes"
git log -1 --format=%b | sed '/^NaviWealth-Release: /d' > "$notes"
{
  cat "$notes"
  printf '\n[Release build](https://github.com/%s/actions/runs/%s) · commit `%s`.\n' \
    "$GITHUB_REPOSITORY" "$GITHUB_RUN_ID" "$GITHUB_SHA"
} > "$work/github-notes"
# NSH infers the ABI from the input name. Publish one stable APK, not a
# second copy under the CLI's versioned name.
base="https://github.com/${GITHUB_REPOSITORY}/releases/download/$tag"
archive="$work/NaviWealth-${tag#nsh-v}-android-aarch64.apk"
ln -s "$(realpath "$artifact/NaviWealth.apk")" "$archive"
nsh update-manifest --entry apps/nsh-client --notes "$notes" \
  --base-url "$base" --out "$work" "$archive"
jq -e --arg url "$base/NaviWealth.apk" '
  select(.platforms["android-aarch64"] | .size > 0 and (.sha256 | test("^[a-f0-9]{64}$"))) |
  .platforms["android-aarch64"].url = $url
' "$work/latest.json" > "$artifact/latest.json"
(cd "$artifact" && sha256sum NaviWealth.apk latest.json > SHA256SUMS)
assets=("$artifact/NaviWealth.apk" "$artifact/latest.json" "$artifact/SHA256SUMS")

# Create the immutable annotated tag only after signing and manifest generation.
if ! git show-ref --verify --quiet "refs/tags/$tag"; then
  git -c user.name='github-actions[bot]' -c user.email='41898282+github-actions[bot]@users.noreply.github.com' \
    tag -a "$tag" -m "$title" "$GITHUB_SHA"
  git push origin "refs/tags/$tag"
fi
if [[ "$draft" == true ]]; then
  gh release upload "$tag" --clobber "${assets[@]}"
  gh release edit "$tag" --draft=false --latest --title "$title" --notes-file "$work/github-notes"
else
  gh release create "$tag" --verify-tag --latest --title "$title" --notes-file "$work/github-notes" "${assets[@]}"
fi
verify_published
