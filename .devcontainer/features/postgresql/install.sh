#!/usr/bin/env bash
set -eu

# Feature options
PG_MAJOR_VERSION="${VERSION:?VERSION option must be set to a PostgreSQL major version}"

# Other variables
INSTALL_PREFIX="/usr/local/pgsql"
TARGET_USER=$_REMOTE_USER

echo "Installing PostgreSQL $PG_MAJOR_VERSION for user $TARGET_USER..."

# Install postgresql-common from the distribution. It ships the signing key and setup script
# for the official PostgreSQL APT repository (apt.postgresql.org).
apt-get update
DEBIAN_FRONTEND=noninteractive apt-get -y install --no-install-recommends \
    ca-certificates postgresql-common

# Don't create (and start) a system-wide cluster, the server is run by the user via pg-start.sh
mkdir -p /etc/postgresql-common/createcluster.d
echo "create_main_cluster = false" > /etc/postgresql-common/createcluster.d/devcontainer.conf

# Add the PostgreSQL APT repository (signed packages)
/usr/share/postgresql-common/pgdg/apt.postgresql.org.sh -y

# Install server, PostGIS, client and libpq headers
DEBIAN_FRONTEND=noninteractive apt-get -y install --no-install-recommends \
    "postgresql-${PG_MAJOR_VERSION}" "postgresql-${PG_MAJOR_VERSION}-postgis-3" libpq-dev
apt-get clean && rm -rf /var/lib/apt/lists/*

# Stable path for the versioned binaries (PATH is set via containerEnv in devcontainer-feature.json)
ln -sfn "/usr/lib/postgresql/${PG_MAJOR_VERSION}" "$INSTALL_PREFIX"

# Allow the user to create the server socket in /var/run/postgresql (group-writable by postgres)
install -d -m 2775 -o postgres -g postgres /var/run/postgresql
usermod -aG postgres "$TARGET_USER"

# Add start script
STARTSCRIPT=/usr/local/bin/pg-start.sh
cat > $STARTSCRIPT << 'EOF'
#!/usr/bin/env bash
PGDATA="${PGDATA:-$HOME/pgdata}"

if [ ! -d "$PGDATA" ] || [ ! -f "$PGDATA/PG_VERSION" ]; then
    echo "Initializing PostgreSQL data directory at $PGDATA..."
    initdb -D "$PGDATA"
fi

# Ensure the data directory matches the installed major version
DATA_VERSION=$(cat "$PGDATA/PG_VERSION")
INSTALLED_VERSION=$(postgres --version | awk '{print $3}' | grep -oE '^[0-9]+')
if [ "$DATA_VERSION" != "$INSTALLED_VERSION" ]; then
    echo "ERROR: Data directory $PGDATA was created by PostgreSQL $DATA_VERSION," >&2
    echo "but PostgreSQL $INSTALLED_VERSION is installed. Either install version $DATA_VERSION" >&2
    echo "again, or migrate the data (e.g. dump with the old version and restore with the new" >&2
    echo "one) and then recreate the pgdata volume." >&2
    exit 1
fi

# Remove stale PID file left over from a previous container run. PIDs are reused across container
# restarts, so PostgreSQL could mistake an unrelated process for a running server.
PIDFILE="$PGDATA/postmaster.pid"
if [ -f "$PIDFILE" ]; then
    PID=$(head -n1 "$PIDFILE")
    if [ "$(cat "/proc/$PID/comm" 2>/dev/null)" != "postgres" ]; then
        echo "Removing stale PID file $PIDFILE..."
        rm -f "$PIDFILE"
    fi
fi

pg_ctl -D "$PGDATA" -l "$PGDATA/logfile" -w start

if [ -n "$PGDATABASE" ]; then
    DB_EXISTS=$(psql -d postgres -tA -v dbname="$PGDATABASE" \
        <<< "SELECT 1 FROM pg_database WHERE datname = :'dbname'")
    if [ "$DB_EXISTS" != "1" ]; then
        echo "Creating database '$PGDATABASE'..."
        createdb "$PGDATABASE"
    fi
fi
EOF
chmod +x $STARTSCRIPT

# Verify installation
if [ -x "$INSTALL_PREFIX/bin/pg_ctl" ]; then
    echo "PostgreSQL installed successfully!"
    "$INSTALL_PREFIX/bin/pg_ctl" --version
else
    echo "PostgreSQL installation failed"
    exit 1
fi
