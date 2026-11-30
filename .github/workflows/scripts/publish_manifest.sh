#!/usr/bin/env bash
set -euo pipefail

: "${DIGESTS_DIR:?}" "${IMAGE_NAME:?}" "${IMAGE_TAG:?}" "${LATEST_TAG:?}" "${GITHUB_OUTPUT:?}"

shopt -s nullglob dotglob
digest_files=("$DIGESTS_DIR"/*)
if [[ ${#digest_files[@]} -ne 2 ]]; then
  printf '::error::Expected two architecture digests, found %s.\n' "${#digest_files[@]}" >&2
  exit 1
fi

sources=()
for digest_file in "${digest_files[@]}"; do
  digest="${digest_file##*/}"
  if [[ ! -f "$digest_file" || ! "$digest" =~ ^[a-f0-9]{64}$ ]]; then
    printf '::error::Invalid architecture digest file: %s\n' "$digest_file" >&2
    exit 1
  fi
  sources+=("$IMAGE_NAME@sha256:$digest")
done

docker buildx imagetools create \
  --tag "$IMAGE_NAME:$LATEST_TAG" \
  --tag "$IMAGE_NAME:$IMAGE_TAG" \
  "${sources[@]}"
digest=$(docker buildx imagetools inspect "$IMAGE_NAME:$IMAGE_TAG" --format '{{.Manifest.Digest}}')
if [[ ! "$digest" =~ ^sha256:[a-f0-9]{64}$ ]]; then
  printf '::error::Registry returned an invalid manifest digest.\n' >&2
  exit 1
fi
printf 'digest=%s\n' "$digest" >> "$GITHUB_OUTPUT"
