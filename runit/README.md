# Enhanced Runit Service Manager

A pure Rust implementation of an enhanced runit service manager with modern features.

## Features

1. **Service Dependency Graph (sv-deps)** - Topological sorting, cycle detection, parallel startup planning
2. **Parallel Service Startup** - Concurrent service startup with dependency resolution
3. **Service Health Checks** - Configurable health checks with automatic restart on failure
4. **Resource Limits (cgroups v2)** - CPU, memory, I/O, and PID limits via cgroups v2
5. **Log Rotation (svlogd + logrotate)** - Built-in log rotation with compression
6. **Service Templates** - Instantiate services with `@` syntax
7. **Socket Activation (runit-activator)** - systemd-compatible socket activation
8. **Timer Services (runit-timer)** - Calendar and interval timers
9. **User Services** - Per-user runsvdir with linger support
10. **Systemd Migration** - Convert systemd units to runit services
11. **Prometheus Monitoring** - Metrics exporter for observability

## Architecture

```
runit/
├── runit-core/          # Core service management primitives
├── runit-deps/          # Dependency graph and resolution
├── runit-health/        # Health checks and restart management
├── runit-cgroups/       # cgroups v2 resource management
├── runit-log/           # Log rotation and svlogd
├── runit-template/      # Service templates and instantiation
├── runit-activator/     # Socket activation
├── runit-timer/         # Timer services
├── runit-user/          # User services
├── runit-migrate/       # Systemd migration
├── runit-prometheus/    # Prometheus metrics
├── sv/                  # Service control CLI
├── sv-deps/             # Dependency analysis CLI
├── svlogd/              # Log daemon
├── runsvdir/            # Service supervisor
└── runit-ctl/           # HTTP control interface
```

## Building

```bash
cargo build --release --workspace
```

## Installation

```bash
cargo install --path sv --path sv-deps --path svlogd --path runsvdir --path runit-ctl
```

## Usage

### Service Control (sv)

```bash
# Start a service
sv start nginx

# Stop a service
sv stop nginx

# Restart a service
sv restart nginx

# Check status
sv status nginx

# Enable/disable service
sv enable nginx
sv disable nginx

# View dependencies
sv-deps graph nginx
sv-deps startup-order

# Check for cycles
sv-deps check-cycles
```

### Log Daemon (svlogd)

```bash
# Run log daemon for a service
svlogd -s nginx --max-size 100M --max-files 10

# With custom rotation
svlogd -s nginx --rotate-interval hourly --compress
```

### Service Supervisor (runsvdir)

```bash
# Start supervisor
runsvdir /etc/runit/sv

# With custom config
runsvdir -c /etc/runit/runit.toml
```

### HTTP Control Interface (runit-ctl)

```bash
# Start HTTP API
runit-ctl --http-addr 0.0.0.0:8080

# API endpoints:
# GET  /services              - List services
# GET  /services/:name        - Get service info
# POST /services/:name/start  - Start service
# POST /services/:name/stop   - Stop service
# POST /services/:name/restart - Restart service
# GET  /metrics               - Prometheus metrics
```

## Configuration

Create `/etc/runit/runit.toml`:

```toml
service_dir = "/etc/runit/sv"
log_dir = "/var/log/runit"
control_socket = "/run/runit/control"

parallel_startup = true
max_parallel = 4

cgroups_v2 = true
cgroups_root = "/sys/fs/cgroup"

health_checks = true
default_health_interval = "30s"

log_rotation = true

[prometheus]
enabled = true
address = "127.0.0.1:9090"
path = "/metrics"
```

## Service Definition

Services are defined in `/etc/runit/sv/<name>/`:

```
myapp/
├── run              # Main run script
├── finish           # Optional finish script
├── conf             # TOML configuration
├── metadata.toml    # Service metadata
└── conf.d/          # Drop-in configuration
```

Example `run` script:
```sh
#!/bin/sh
exec myapp --config /etc/myapp/config.toml
```

Example `conf`:
```toml
description = "My Application"
version = "1.0.0"

[run]
command = "myapp"
args = ["--config", "/etc/myapp/config.toml"]
user = "myapp"
group = "myapp"
restart = "on-failure"

[run.health_check]
command = "myapp-health"
interval = "30s"
timeout = "10s"
retries = 3

[run.limits]
memory_limit = "512MB"
cpu_quota = "50%"
```

## Socket Activation

Define socket-activated services:

```toml
# In service conf
[run]
type = "socket"

[socket]
listen = "tcp:127.0.0.1:8080"
```

## Timer Services

```toml
# In service conf
[run]
type = "timer"

[timer]
on_calendar = "*-*-* *:*:00"  # Every minute
persistent = true
```

## Template Services

Create template in `/etc/runit/templates/web@.tmpl`:

```toml
---
name = "web"
description = "Web server template"
schema = { port = { type = "integer", required = true } }
defaults = { port = 8080 }
tags = ["web"]
---

{
  "name": "web@{{ instance }}",
  "command": "nginx",
  "args": ["-p", "/var/www/{{ instance }}", "-c", "nginx.conf"],
  "env": { "PORT": "{{ params.port }}" }
}
```

Instantiate:
```bash
sv start web@site1
sv start web@site2
```

## Systemd Migration

```bash
# Analyze systemd units
runit-migrate analyze

# Migrate specific unit
runit-migrate migrate nginx.service

# Migrate all
runit-migrate migrate-all
```

## Prometheus Metrics

Available metrics:
- `runit_service_up` - Service up/down status
- `runit_service_state` - Service state
- `runit_service_pid` - Service PID
- `runit_service_restarts_total` - Restart count
- `runit_service_uptime_seconds` - Uptime
- `runit_health_check_duration_seconds` - Health check latency
- `runit_supervisor_uptime_seconds` - Supervisor uptime

## License

MIT OR Apache-2.0