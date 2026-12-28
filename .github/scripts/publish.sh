set -euo pipefail
tag=$GITHUB_REF_NAME
repo="repos/$GITHUB_REPOSITORY"
# Refuse to replace an existing public release. A retry may resume our draft.
id=$(gh api "$repo/releases" --paginate --jq ".[] | select(.tag_name==\"$tag\") | .id")
if [[ -z "$id" ]]; then
  id=$(gh api --method POST "$repo/releases" -f tag_name="$tag" -f name="OpenBud $tag" \
    -F draft=true -F "body=@docs/releases/$tag.md" --jq .id)
fi
release="$repo/releases/$id"
gh api "$release" | jq -e --arg tag "$tag" '.draft and .tag_name==$tag and .author.login=="github-actions[bot]"'
gh release upload "$tag" dist/* --clobber
mkdir downloaded
gh api "$release/assets" --jq '.[] | [.id,.name] | @tsv' > assets.tsv
test "$(wc -l < assets.tsv)" -eq 8
while IFS=$'\t' read -r asset name; do
  [[ "$name" != */* && -f "dist/$name" ]]
  gh api "$repo/releases/assets/$asset" -H 'Accept: application/octet-stream' > "downloaded/$name"
done < assets.tsv
cmp dist/SHA256SUMS.txt downloaded/SHA256SUMS.txt
(cd downloaded && sha256sum --check SHA256SUMS.txt)
gh api --method PATCH "$release" -F draft=false -f make_latest=true --jq .html_url
