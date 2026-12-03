#!/usr/bin/env bash
# Create the role and databases expected by the checked-in .env file.
# Idempotent: safe to run on every container start.
set -euo pipefail

ROLE=flugbuech
PASSWORD=flugbuech-dev-password

# Superuser is required because the migrations run `CREATE EXTENSION postgis`
psql -d postgres -v ON_ERROR_STOP=1 -q <<EOF
SELECT format('CREATE ROLE %I LOGIN SUPERUSER PASSWORD %L', '$ROLE', '$PASSWORD')
WHERE NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = '$ROLE')
\gexec
EOF

for DB in flugbuech flugbuech_test; do
    psql -d postgres -v ON_ERROR_STOP=1 -q <<EOF
SELECT format('CREATE DATABASE %I OWNER %I', '$DB', '$ROLE')
WHERE NOT EXISTS (SELECT 1 FROM pg_database WHERE datname = '$DB')
\gexec
ALTER DATABASE $DB OWNER TO $ROLE;
EOF
done
