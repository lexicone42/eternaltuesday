#!/usr/bin/env bash
# Ship the Discord bot: build the Lambda zip, push it to the live function,
# and (with --register) register the slash commands with Discord.
#
#   scripts/ship-bot.sh              # build + update the Lambda code
#   scripts/ship-bot.sh --register   # also register commands; the Bot Token
#                                    # must be on the clipboard (Developer
#                                    # Portal -> Flumph -> Bot -> Reset Token)
#
# The token is read from the clipboard and never printed, logged or saved.
# Needs `aws login` for the Lambda step. The CI role cannot do this one;
# the bot ships from a human's machine on purpose.
set -euo pipefail
cd "$(dirname "$0")/.."

FN=AfterdarkBotStack-flumph
REGION=us-east-1
APP_ID=1526753531670036521
ZIP=target/lambda/flumph/bootstrap.zip

echo "== building flumph"
cargo lambda build --release --arm64 -p flumph
(cd target/lambda/flumph && rm -f bootstrap.zip && zip -q bootstrap.zip bootstrap)
echo "   $(du -h "$ZIP" | cut -f1) zip"

echo "== shipping to $FN"
if aws sts get-caller-identity --query Account --output text >/dev/null 2>&1; then
  aws lambda update-function-code --function-name "$FN" --region "$REGION" --zip-file "fileb://$ZIP" --query LastModified --output text
  for _ in $(seq 1 20); do
    s=$(aws lambda get-function-configuration --function-name "$FN" --region "$REGION" --query LastUpdateStatus --output text)
    [ "$s" = "Successful" ] && { echo "   live"; break; }
    sleep 3
  done
else
  # CI ships the bot's code on every push now; a local push is a shortcut,
  # not a requirement. Registration is the step only a human can do.
  echo "   not logged in; skipping the code push (CI ships it on push)"
fi

if [ "${1:-}" = "--register" ]; then
  echo "== registering slash commands"
  TOKEN="$(pbpaste | tr -d '[:space:]')"
  case "$TOKEN" in
    MT*) ;;
    *) echo "   the clipboard does not hold a bot token (they start with MT and are ~70 characters)"; echo "   Developer Portal -> Flumph -> Bot -> Reset Token, copy, run again"; exit 1 ;;
  esac
  # Build first, quietly, then run the binary itself with the token in its
  # environment: nothing echoes a command line, and the token is in no
  # argument list.
  cargo build --release -q -p flumph
  DISCORD_BOT_TOKEN="$TOKEN" target/release/flumph register --app-id "$APP_ID"
  unset TOKEN
  # Do not leave the token on the clipboard.
  printf '' | pbcopy
  echo "   registered; Discord can take up to an hour to show a new global command"
fi
echo "== done"
