#!/usr/bin/env bash
# A fresh disposable instance, never the configured application database.
set -eu
password=$(openssl rand -hex 18)
case "${1:-}" in
  postgres)
    port=5432
    id=$(docker run -d --rm -e POSTGRES_PASSWORD="$password" -e POSTGRES_DB=ab -p 127.0.0.1::5432 postgres:17-alpine)
    account="postgres://postgres"
    ;;
  mysql)
    port=3306
    id=$(docker run -d --rm -e MYSQL_ROOT_PASSWORD="$password" -e MYSQL_DATABASE=ab -e MYSQL_USER=ab -e MYSQL_PASSWORD="$password" -p 127.0.0.1::3306 mysql:8.4)
    account="mysql://ab"
    ;;
  *) echo 'expected postgres or mysql' >&2; exit 2;;
esac
trap 'docker stop "$id" >/dev/null' EXIT
endpoint=$(docker port "$id" "$port/tcp")
for i in $(seq 1 90); do
  if [ "$1" = postgres ]; then
    if docker exec "$id" pg_isready -h 127.0.0.1 -U postgres -d ab >/dev/null; then break; fi
  elif docker exec "$id" mysqladmin ping -h 127.0.0.1 --silent; then break
  fi
  sleep 1
done
AB_TEST_DATABASE_URL="$account:$password@$endpoint/ab" python3 tests/lifecycle.py
