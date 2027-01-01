#!/usr/bin/env bash
# Starts a throwaway SonarQube in Docker on 127.0.0.1 for gitcraft's live tests
# (src/analysis/sonar/live_tests.rs), and has the real scanner analyze small projects on it:
#
#   gitcraft:live     a private project: a clean first analysis, then 1,201 new findings
#   gitcraft:failed   its newest analysis was refused by the server
#   gitcraft:pending  its newest analysis waits in the queue, which is paused for good
#
#   ci/sonar-server.sh 9000 sonar.env
#   set -a; . ./sonar.env; set +a
#   cargo test sonar::live -- --ignored
#   docker rm -f -v gitcraft-sonar-9000
#
# What the tests need is appended to the env file (default: printed):
#   GITCRAFT_SONAR_URL, GITCRAFT_SONAR_HEAD (the commit analyzed last),
#   GITCRAFT_SONAR_TOKEN (may browse the projects), GITCRAFT_SONAR_STRANGER_TOKEN (may not)
#
# SONAR_IMAGE picks the server, e.g. sonarqube:9.9-community (default: the current Community
# Build). It needs about 4 GB of memory, a kernel with vm.max_map_count of 262144 or more, and a
# disk that is less than 90% full.
set -euo pipefail

port=${1:?port}
env_file=${2:-/dev/stdout}
image=${SONAR_IMAGE:-sonarqube:community}
scanner=${SONAR_SCANNER_IMAGE:-sonarsource/sonar-scanner-cli:latest}
name="gitcraft-sonar-$port"
root="http://127.0.0.1:$port"
# This computer only: never through a proxy.
export NO_PROXY='*' no_proxy='*'

docker rm -f -v "$name" >/dev/null 2>&1 || true
docker run -d --name "$name" -p "127.0.0.1:$port:9000" \
  -e SONAR_TELEMETRY_ENABLE=false -e SONAR_UPDATECENTER_ACTIVATE=false "$image" >/dev/null
echo "Starting $image" >&2
for _ in $(seq 1 150); do
  if curl -fs "$root/api/system/status" 2>/dev/null | grep -q '"status":"UP"'; then
    break
  fi
  if [ "$(docker inspect -f '{{.State.Running}}' "$name")" != true ]; then
    echo "$image stopped while starting:" >&2
    docker logs --tail 40 "$name" >&2
    exit 1
  fi
  sleep 2
done
if ! version=$(curl -fsS "$root/api/server/version"); then
  docker logs --tail 40 "$name" >&2
  exit 1
fi

password="Aa1!$(od -An -N12 -tx1 /dev/urandom | tr -d ' \n')"
curl -fsS -u admin:admin -X POST "$root/api/users/change_password" \
  --form-string login=admin --form-string previousPassword=admin --form-string "password=$password"
# post <path> <field=value>...: as the administrator
post() {
  local path=$1 fields=() field
  shift
  for field in "$@"; do fields+=(--form-string "$field"); done
  curl -fsS -u "admin:$password" -X POST "$root/$path" "${fields[@]}"
}
token() {
  post api/user_tokens/generate name=gitcraft-tests "login=$1" | sed -n 's/.*"token":"\([^"]*\)".*/\1/p'
}

for user in reader stranger; do
  post api/users/create "login=$user" "name=$user" "password=$password" >/dev/null
done
admin_token=$(token admin)
reader_token=$(token reader)
stranger_token=$(token stranger)
for project in live failed pending; do
  post api/projects/create "project=gitcraft:$project" "name=$project" visibility=private >/dev/null
  for permission in user codeviewer; do
    post api/permissions/remove_group groupName=sonar-users \
      "projectKey=gitcraft:$project" "permission=$permission"
    post api/permissions/add_user login=reader \
      "projectKey=gitcraft:$project" "permission=$permission"
  done
done

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
commit() {
  git -C "$work" add -A
  git -C "$work" -c user.name=gitcraft -c user.email=tests@example.org -c commit.gpgsign=false \
    commit -q -m "$1"
}
# Before 10.0 a scanner sends its token as the login.
case "$version" in
  [789].*) login=sonar.login ;;
  *) login=sonar.token ;;
esac
# scan <project> <version> [scanner argument]...: analyzes the work tree
scan() {
  local project=$1 release=$2
  shift 2
  # As root, and from a copy: the folder belongs to whoever runs this, and stays as it is.
  if ! docker run --rm --user 0 --network "container:$name" -v "$work:/source:ro" \
    --entrypoint sh "$scanner" -c 'cp -r /source /tmp/source && cd /tmp/source && exec sonar-scanner "$@"' \
    scan -Dsonar.host.url=http://127.0.0.1:9000 "-D$login=$admin_token" \
    "-Dsonar.projectKey=gitcraft:$project" "-Dsonar.projectVersion=$release" \
    -Dsonar.sources=. -Dsonar.python.version=3 "$@" >"$work.log" 2>&1; then
    tail -n 30 "$work.log" >&2
    rm -f "$work.log"
    return 1
  fi
  rm -f "$work.log"
}
# settled <project>: waits for the server to have processed the analysis, and prints how it ended
settled() {
  local tasks
  for _ in $(seq 1 60); do
    # As the reader: an administrator may not browse a private project just for being one.
    tasks=$(curl -fsS -u "$reader_token:" "$root/api/ce/component?component=gitcraft:$1")
    case "$tasks" in
      *'"queue":[]'*'"current":'*)
        echo "$tasks" | sed -n 's/.*"status":"\([A-Z]*\)".*/\1/p'
        return
        ;;
    esac
    sleep 1
  done
  echo "the analysis of $1 didn't end" >&2
  return 1
}
expect() {
  local status
  status=$(settled "$1")
  [ "$status" = "$2" ] || { echo "the analysis of $1 ended as $status, not $2" >&2; exit 1; }
}

git init -q -b main "$work"
mkdir -p "$work/src/Mit Leer"
printf 'def first(a, b):\n    return a + b\n' >"$work/src/app.py"
commit first
for project in live failed pending; do
  scan "$project" 1
  expect "$project" SUCCESS
done
# New code is what was committed after the first analysis.
sleep 2
for n in $(seq 1 1199); do
  printf 'def f%s(a):\n    return a == a\n\n\n' "$n"
done >"$work/src/many.py"
# Sorts before many.py, so that it is among the 1,000 findings gitcraft lists.
printf 'def last(a):\n    return a == a\n' >"$work/src/Mit Leer/größe #1.py"
# The worst one is in the last file: a list cut by file would miss it.
printf 'def one(a):\n    return a\n\n\none(1, 2)\n' >"$work/src/zuletzt.py"
commit second
scan live 2
expect live SUCCESS
# An analysis dated before the last one is refused.
scan failed 2 -Dsonar.projectDate=2001-01-01
expect failed FAILED
post api/ce/pause
scan pending 2

echo "SonarQube $version is up on $root" >&2
# Throwaway tokens of a throwaway server, but they still stay out of CI logs.
if [ "${GITHUB_ACTIONS:-}" = true ]; then
  echo "::add-mask::$reader_token"
  echo "::add-mask::$stranger_token"
fi
{
  echo "GITCRAFT_SONAR_URL=$root"
  echo "GITCRAFT_SONAR_HEAD=$(git -C "$work" rev-parse HEAD)"
  echo "GITCRAFT_SONAR_TOKEN=$reader_token"
  echo "GITCRAFT_SONAR_STRANGER_TOKEN=$stranger_token"
} >>"$env_file"
