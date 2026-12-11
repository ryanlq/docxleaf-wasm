#!/usr/bin/env bash
set -euo pipefail

work="${1:-${TMPDIR:-/tmp}/docxleaf-sweep}"
manifest="$(cd "$(dirname "$0")/../.." && pwd)/Cargo.toml"

libraries=(
  "mammoth.js https://github.com/mwilliamson/mammoth.js 46b90953765e0bbd64be32b07f167ca83464aa41"
  "markitdown https://github.com/microsoft/markitdown 06dd724d5ea980f03a25de87a02f5d25c68addd3"
  "python-docx https://github.com/python-openxml/python-docx e45454602b53e8e572b179ccf1c91093ec9f4ed7"
  "docx2python https://github.com/ShayHill/docx2python 66b1ae3e24ffa7040ed5244490ce2872ac2e86bb"
  "poi https://github.com/apache/poi 2e87c6f045a251a5687016b3d1726ff55996195b"
  "docx4j https://github.com/plutext/docx4j 568acb4171238d85e6a3301bdba5efe2be3222df"
)

mkdir -p "$work"
for library in "${libraries[@]}"; do
  read -r name url commit <<<"$library"
  if [ ! -d "$work/$name/.git" ]; then
    git init --quiet "$work/$name"
    git -C "$work/$name" fetch --quiet --depth 1 "$url" "$commit"
    git -C "$work/$name" checkout --quiet FETCH_HEAD
  fi
done

cargo build --quiet --release --manifest-path "$manifest" --example to_markdown
binary="$(cargo metadata --format-version 1 --no-deps --manifest-path "$manifest" | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')/release/examples/to_markdown"

read_files=0
errors=0
failures=0
while IFS= read -r -d '' file; do
  read_files=$((read_files + 1))
  status=0
  timeout 10 "$binary" "$file" >/dev/null 2>&1 || status=$?
  case "$status" in
    0) ;;
    1) errors=$((errors + 1)) ;;
    *)
      failures=$((failures + 1))
      echo "exit $status: $file"
      ;;
  esac
done < <(find "$work" \( -name '*.docx' -o -name '*.doc' \) -not -path '*/.git/*' -print0)

echo "$read_files files, $errors read as errors, $failures panics or timeouts"
[ "$failures" -eq 0 ]
