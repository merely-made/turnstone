#!/usr/bin/env bash
# Run at the workspace root. Pass a directory to retain both production trees.
set -euo pipefail
out=${1:-$(mktemp -d)}
mkdir -p "$out"
echo "Production dependency reports in $out"
for features in gemini gemini,markdown; do
    tree="$out/$features.tree"
    cargo tree -p pelt --locked --no-default-features --features "$features" \
        --edges normal,features --prefix none --format '{p} [{f}]' > "$tree"
    # Inspect unified crate features too. A shared package may have acquired
    # a client or reader from a different branch of the dependency tree.
    if grep -E '^(netfetcher|mere-fetch|reqwest|hyper|http|buckram|genet-buckram|genet-livery|livery|genet-scripted|genet-static-dom|html5ever|script-engine-api|boa_engine|nova_vm|rustpython-vm|mlua|gather|jotdown|misfin|(finger|gopher|guppy|nex|scroll|spartan)-protocol) v' "$tree" ||
        grep -E '^(errand|gemini-protocol|mere-lanes|nematic) v.*(\[|,)(server|serve|transport|tls|codecs|readers|html-fragment|smolweb|reader)(,|\])' "$tree"; then
        echo "Unexpected dependency in $features" >&2
        exit 1
    fi
    grep -E '^gemini-protocol v.*\[.*client-tls' "$tree"
    grep -E '^mere-fetch-gemini v' "$tree"
    grep -E '^nematic v.*\[.*gemtext' "$tree"
    grep -E '^mere-lanes v.*\[.*gemtext' "$tree"
    if [[ $features == gemini ]]; then
        if grep -E '^(pulldown-cmark v|(mere-lanes|nematic) v.*\[.*markdown)' "$tree"; then
            echo 'Markdown leaked into the Gemtext build' >&2
            exit 1
        fi
    else
        grep -E '^pulldown-cmark v' "$tree"
        grep -E '^nematic v.*\[.*markdown' "$tree"
    fi
done
