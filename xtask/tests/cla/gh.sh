# Stands in for `gh api`: answers from the files in $SCENARIO and records what was posted.
set -euo pipefail
shift

fail() {
  echo "gh: $1" >&2
  exit 1
}

if [[ "$1" == graphql ]]; then
  [[ "$*" == *baseRefName* ]] || fail "the query reads no baseRefName"
  cat "$SCENARIO/commits.json"
  exit 0
fi

path="" put="" body="" state="" branch="" content=""
for arg in "$@"; do
  case "$arg" in
    repos/*) path=$arg ;;
    PUT) put=1 ;;
    body=*) body=${arg#body=} ;;
    state=*) state=${arg#state=} ;;
    branch=*) branch=${arg#branch=} ;;
    content=*) content=${arg#content=} ;;
    *) ;;
  esac
done

save_record() {
  [[ "$branch" == cla-signatures ]] || fail "wrote to the branch '$branch'"
  echo >>"$SCENARIO/puts"
  (($(wc -l <"$SCENARIO/puts") > $(<"$SCENARIO/conflicts"))) || fail "is at abc but expected def (HTTP 409)"
  printf '%s' "${path#*/contents/}" >"$SCENARIO/record_path"
  base64 -d <<<"$content" >"$SCENARIO/record"
}

signature() {
  local key=${path#*signatures/}
  if [[ -n "$put" ]]; then
    save_record
  elif [[ -e "$SCENARIO/api_error" ]]; then
    fail "boom (HTTP 500)"
  else
    grep -qxF "${key%.json*}" "$SCENARIO/signed" || fail "Not Found (HTTP 404)"
  fi
}

pull() {
  [[ ! -e "$SCENARIO/pull_error" ]] || fail "boom (HTTP 502)"
  cat "$SCENARIO/pull.json"
}

# Later listings answer from late.json, as if a pull request opened during the run.
open_pulls() {
  local number
  echo >>"$SCENARIO/listings"
  number=$(wc -l <"$SCENARIO/listings")
  [[ ! -e "$SCENARIO/failed_listing" ]] || ((number != $(<"$SCENARIO/failed_listing"))) || fail "boom (HTTP 502)"
  if ((number == 1)); then
    cat "$SCENARIO/open.json"
  else
    cat "$SCENARIO/late.json"
  fi
}

case "$path" in
  */statuses/*) echo "$state" >>"$SCENARIO/states" ;;
  */contents/signatures/*) signature ;;
  */pulls/[0-9]*) pull ;;
  */pulls\?*) open_pulls ;;
  */comments | */comments/*)
    if [[ -n "$body" ]]; then
      printf '%s' "$body" >"$SCENARIO/comment"
    else
      cat "$SCENARIO/comments.json"
    fi
    ;;
  *) ;;
esac
