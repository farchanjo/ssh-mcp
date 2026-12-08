####################################
# STAGE 1: Build the binary
####################################
FROM rust:alpine@sha256:8d0e82abfdf9a38071e07cabc5afba4ddbe077631a80e4e742a760c38beadc33 AS builder

# Copy the actual source code
WORKDIR /usr/src/ssh-mcp
COPY . .

# Build the actual binary
RUN apk update && apk add --no-cache \
    bash openssl-dev zlib-dev musl-dev sccache \
    openssl-libs-static zlib-static \
    && rm -rf /var/cache/apk/*
RUN cargo build --release

####################################
# STAGE 2: Create the runtime image
####################################
FROM alpine:latest@sha256:f59abe656b692d901e184be3445e084786602108599d2a51d229c0f5a48c71bf

RUN apk update && apk add --no-cache \
    ca-certificates \
    libssl3 \
    && rm -rf /var/cache/apk/*

# Create a non-root user to run the application
RUN addgroup -S ssh-mcp && adduser -S -G ssh-mcp ssh-mcp
USER ssh-mcp
WORKDIR /home/ssh-mcp

# Copy the binary from the builder stage
COPY --from=builder /usr/src/ssh-mcp/target/release/ssh-mcp /usr/local/bin/ssh-mcp
COPY --from=builder /usr/src/ssh-mcp/target/release/ssh-mcp-stdio /usr/local/bin/ssh-mcp-stdio

# Expose the port the app runs on
EXPOSE 8000

# Command to run the application
CMD ["ssh-mcp"] 