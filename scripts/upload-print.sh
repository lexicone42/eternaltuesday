#!/usr/bin/env bash
# Upload the full-resolution print PDFs from the Desktop to the site bucket,
# under comics/<slug>/print/, which the deploy sync leaves alone.
#   scripts/upload-print.sh            # all three books
#   scripts/upload-print.sh iv         # one book (ii | iii | iv)
# Needs `aws login`. The site links these through public/comics/<slug>/print.json.
set -euo pipefail
B=afterdarksitestack-sitebucket-2fh1jiunaql8
REGION=us-east-1
aws sts get-caller-identity --query Account --output text >/dev/null 2>&1 || { echo "not logged in: run 'aws login' first"; exit 1; }
books="${1:-ii iii iv}"
for b in $books; do
  case $b in ii) n=02;; iii) n=03;; iv) n=04;; *) echo "unknown book $b"; exit 1;; esac
  for pair in "for-print print" "letter digest"; do
    set -- $pair
    src=~/Desktop/afterdark-$n-$1.pdf
    [ -f "$src" ] || { echo "missing $src"; exit 1; }
    aws s3 cp "$src" "s3://$B/comics/session-$b/print/afterdark-$n-$2.pdf" --region "$REGION" --content-type application/pdf --cache-control "public, max-age=86400" --only-show-errors
    echo "  session-$b/print/afterdark-$n-$2.pdf  $(du -h "$src" | cut -f1)"
  done
done
# The CDN caches these for a day; a wildcard is only honoured at the END of
# an invalidation path, so each book's prefix is named.
paths=""; for b in $books; do paths="$paths /comics/session-$b/print/*"; done
inv=$(aws cloudfront create-invalidation --distribution-id EHGW822HKGCV9 --paths $paths --query Invalidation.Id --output text)
echo "  invalidating $inv"
aws cloudfront wait invalidation-completed --distribution-id EHGW822HKGCV9 --id "$inv"
echo "done"
