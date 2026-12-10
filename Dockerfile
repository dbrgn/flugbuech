###### FRONTEND ######

# Build frontend resources in node container
FROM node:26-slim AS frontend-build

# Git commit for builds that are not releases, shown as part of the version (see README.md)
ARG GIT_COMMIT=""

# Build with npm
COPY frontend /build/flugbuech/
RUN cd /build/flugbuech && npm ci && npm run build


###### BACKEND ######

# Build server resources in rust container
FROM docker.io/rust:1-trixie AS backend-build

# Build binary
COPY . /build/flugbuech/
RUN cd /build/flugbuech && cargo build --release --locked


###### RUNTIME ######

FROM debian:13-slim

# Install init process and other dependencies
RUN apt-get update -q \
 && apt-get -y -q install --no-install-recommends dumb-init libpq5 \
 && rm -rf /var/lib/apt/lists/*

# Create users and directories
RUN groupadd -g 1000 flugbuech \
 && useradd -m -u 1000 -g 1000 -s /bin/bash flugbuech
RUN mkdir /flugbuech \
 && chown flugbuech:flugbuech /flugbuech/ \
 && chmod 0700 /flugbuech/
RUN mkdir /static \
 && chown flugbuech:flugbuech /static/ \
 && chmod 0700 /static/

# Copy backend files
COPY --from=backend-build --chown=flugbuech:flugbuech /build/flugbuech/target/release/flugbuech-api /flugbuech/flugbuech-api
COPY --from=backend-build --chown=flugbuech:flugbuech /build/flugbuech/Rocket.toml /flugbuech/Rocket.toml

# Copy frontend files
COPY --from=frontend-build --chown=flugbuech:flugbuech /build/flugbuech/build /flugbuech/static

# Specify workdir and user
WORKDIR /flugbuech
USER flugbuech

# Create volumes
VOLUME ["/static"]

ENV RUST_BACKTRACE=1
ADD entrypoint.sh /flugbuech/entrypoint.sh
ENTRYPOINT ["/usr/bin/dumb-init", "--"]
CMD ["/bin/bash", "/flugbuech/entrypoint.sh"]
