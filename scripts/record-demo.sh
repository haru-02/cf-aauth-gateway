#!/usr/bin/env bash
set -euo pipefail

url='https://haru-portfolio-staging.rahulbalaji78.workers.dev/career'
provider='https://haru-02-aauth-agent.pages.dev'
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT

stop() { printf '%s\n' "$*" >&2; exit 1; }
scene() { printf '\n── %s ──\n' "$1"; sleep 2; }

challenge() {
  local accept=$1 status
  status=$(curl -sS --max-time 20 -H "Accept: $accept" -D "$tmp/headers" \
    -o "$tmp/body" -w '%{http_code}' "$url")
  printf 'GET /career   Accept: %s   → HTTP %s\n' "$accept" "$status"
  [[ $status == 401 ]] || stop "Expected the gateway to challenge this request."
}

signed_read() {
  # The CLI emits wire events to stderr. Only selected response fields reach the
  # screen. Request headers contain credentials and must stay out of the clip.
  npx --yes --prefer-offline @aauth/fetch@4.0.1 "$url" \
    --agent-provider "$provider" --agent-only --debug 2>&1 >/dev/null |
    node -e '
      const lines = require("fs").readFileSync(0, "utf8").split("\n");
      for (const line of lines) {
        let event;
        try { event = JSON.parse(line); } catch { continue; }
        const r = event?.response;
        if (!Number.isInteger(r?.status)) continue;
        console.log("HTTP " + r.status);
        if (r.status === 200) {
          const experience = r.body?.experience;
          if (!Array.isArray(experience) || !experience.length) process.exit(1);
          if (process.argv[1] === "1") {
            const {role, company, period} = experience[0];
            console.log("First role from the experience array");
            console.log(JSON.stringify({role, company, period}, null, 2));
          }
        } else if (r.body === "Try again later" || r.body === "Agent access suspended"
                   || r.body === "Provider enrollment limit reached") {
          console.log(r.body);
        }
        process.exit(0);
      }
      process.exit(1);
    ' "$1"
}

printf 'Portfolio gateway on Cloudflare\n%s\n' "$url"
scene '1. An anonymous client asks for career history'
challenge application/json
grep -i '^aauth-requirement:' "$tmp/headers" | tr -d '\r'
node -e 'console.log(JSON.parse(require("fs").readFileSync(process.argv[1])).message)' "$tmp/body"
sleep 2

scene '2. A browser asks for the same page'
challenge text/html
grep -q 'class="cf-turnstile"' "$tmp/body" || stop "Expected the Turnstile form."
grep -E '<title>|<button ' "$tmp/body" | sed 's/^[[:space:]]*//'
printf 'Completing this form in a browser opens the career page.\n'
sleep 2

scene '3. A verified agent asks for the same career history'
printf 'Signing each GET with the identity from %s\n' "$provider"
for attempt in 1 2 3 4; do
  if ! reply=$(signed_read "$attempt"); then
    stop "Could not read a signed gateway response. Check network access and the configured AAuth identity."
  fi
  printf '\nSigned GET %s → %s\n' "$attempt" "$reply"
  status=${reply%%$'\n'*}
  case "$status" in
    'HTTP 200') sleep 1 ;;
    'HTTP 429')
      [[ $reply == *$'\nTry again later' ]] || stop "The gateway returned a different limit."
      if [[ $attempt == 1 ]]; then
        stop "The allowance was already spent. Give this identity a quiet minute before another take."
      fi
      printf '\nThis identity has used its allowance. The demo stops here.\n'
      exit 0 ;;
    'HTTP 403') stop "Access denied. Check this identity’s registry status before another take." ;;
    *) stop "Unexpected signed response. Check the staging Worker and trusted provider." ;;
  esac
done
stop "All four reads succeeded. Check whether the 60-second window rolled over or staging policy changed."
