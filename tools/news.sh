#!/usr/bin/env bash
#
#  Zoba
#  news.sh
#
#  Created by Ngonidzashe Mangudya on 29/12/2026.
#  Copyright (c) 2026 Codecraft Solutions.
#
# Writes what is new in the version that Cargo.toml has, the way GitHub shows it.
# The words are the ones people read in Zoba: crates/zoba-update/news.json.
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
jq --raw-output --exit-status --arg version "$version" '
  def part(title): select(. != null and length > 0)
    | "\n## \(title)\n\n" + (map("- **\(.title).** \(.words)") | join("\n"));
  map(select(.version == $version)) | first // error("news.json says nothing about \($version)")
  | .about, (.new | part("New")), (.better | part("Better")), (.know | part("Good to know"))
' crates/zoba-update/news.json
